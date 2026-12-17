//! What is recorded of an AWS error answer. Some repeat the request they refuse: S3's `SignatureDoesNotMatch` holds the
//! canonical request with its `x-amz-security-token`, `ExpiredToken` the token itself, and the JSON services put the
//! canonical request in the message. Those go before the answer is recorded, so that no credential reaches the raw
//! snapshot on disk, whatever the service and the code. The code and the message stay, as everything else does.

use super::protocol::encode_label;
use crate::body::{Body, Element};
use aws_credential_types::Credentials;
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

const REMOVED: &str = "[removed]";

/// What is recorded instead of an error answer that holds a credential and cannot be taken apart.
const ALL_REMOVED: &str = "[removed: the answer held credentials]";

/// The fields S3 repeats the request in, besides `Token-0`, `Token-1`, … (see [`repeats_the_request`]).
const REQUEST_FIELDS: &[&str] = &[
    "AWSAccessKeyId",
    "SignatureProvided",
    "StringToSign",
    "StringToSignBytes",
    "CanonicalRequest",
    "CanonicalRequestBytes",
];

fn repeats_the_request(field: &str) -> bool {
    REQUEST_FIELDS.iter().any(|f| f.eq_ignore_ascii_case(field))
        || field.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("Token-"))
}

/// What looks like a credential in a text, whosever it is: the part to keep is the first group.
fn patterns() -> &'static [Regex] {
    static R: OnceLock<Vec<Regex>> = OnceLock::new();
    R.get_or_init(|| {
        [
            r#"(?i)(x-amz-security-token["']?\s*[:=][ \t]*["']?)[A-Za-z0-9/+=%_-]+"#,
            r"(?i)(\bSignature=)[0-9a-f]{64}\b",
            r"()\b(?:AKIA|ASIA)[A-Z0-9]{16}\b",
        ]
        .map(|re| Regex::new(re).expect("valid"))
        .into()
    })
}

/// The values the request was signed with, as they are and percent-encoded.
struct Signed(Vec<String>);

impl Signed {
    fn new(credentials: &Credentials) -> Signed {
        let values = [
            credentials.session_token().unwrap_or_default(),
            credentials.secret_access_key(),
            credentials.access_key_id(),
        ];
        // A real one is at least 16 characters; a shorter one is a test's, or a word an answer may hold.
        let values = values.into_iter().filter(|v| v.len() >= 16);
        Signed(values.flat_map(|v| [v.to_string(), encode_label(v)]).collect())
    }

    fn clean(&self, text: &str) -> String {
        let mut out = text.to_string();
        for value in &self.0 {
            out = out.replace(value, REMOVED);
        }
        for re in patterns() {
            out = re.replace_all(&out, format!("${{1}}{REMOVED}")).into_owned();
        }
        out
    }

    fn clean_xml(&self, element: &mut Element) {
        element.children.retain(|c| !repeats_the_request(&c.name));
        element.text = self.clean(&element.text);
        for (_, value) in element.attrs.iter_mut() {
            *value = self.clean(value);
        }
        element.children.iter_mut().for_each(|c| self.clean_xml(c));
    }

    fn clean_json(&self, value: &mut Value) {
        match value {
            Value::String(s) => *s = self.clean(s),
            Value::Array(items) => items.iter_mut().for_each(|i| self.clean_json(i)),
            Value::Object(map) => {
                map.retain(|k, _| !repeats_the_request(k));
                map.values_mut().for_each(|v| self.clean_json(v));
            }
            _ => {}
        }
    }
}

/// The error answer `text`, `body` when parsed, without the credentials it holds: those it was signed with, and any
/// other it shows. Byte for byte the same when it holds none.
pub fn without_credentials(text: &str, body: &Body, credentials: &Credentials) -> String {
    let signed = Signed::new(credentials);
    let mut clean = body.clone();
    match &mut clean {
        Body::Empty => {}
        Body::Xml(root) => signed.clean_xml(root),
        Body::Json(value) => signed.clean_json(value),
        Body::Text(t) => {
            let repeats = REQUEST_FIELDS.iter().any(|f| t.contains(f));
            if repeats || signed.clean(t) != *t {
                *t = ALL_REMOVED.into();
            }
        }
    }
    if clean == *body && signed.clean(text) == text {
        return text.to_string();
    }
    let out = clean.serialize();
    // Whatever held one somewhere the tree does not show, such as a JSON key.
    if signed.clean(&out) == out {
        out
    } else {
        ALL_REMOVED.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, in the shape of STS's: none of it was ever issued.
    const KEY: &str = "AKIAABCDEFGHIJKLMNOP";
    const SECRET: &str = "made/up+secret+key+that+signs+nothing+at";

    fn token() -> String {
        format!("IQoJb3JpZ2luX2VjE{}/+w==", "Made0Up1".repeat(20))
    }

    fn clean(text: &str) -> String {
        let credentials = Credentials::new(KEY, SECRET, Some(token()), None, "test");
        without_credentials(text, &Body::parse(text.as_bytes()), &credentials)
    }

    /// Nothing of the credentials is in `text`, nor of the signature.
    fn assert_clean(text: &str) {
        for held in [
            KEY,
            SECRET,
            &token(),
            &encode_label(&token()),
            "Made0Up1",
            &"ab".repeat(32),
        ] {
            assert!(!text.contains(held), "{held} in {text}");
        }
    }

    #[test]
    fn s3_loses_the_request_it_repeats_and_keeps_code_and_message() {
        let token = token();
        let signature = "ab".repeat(32);
        let got = clean(&format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Error><Code>SignatureDoesNotMatch</Code><Message>The request \
             signature we calculated does not match.</Message><AWSAccessKeyId>{KEY}</AWSAccessKeyId>\
             <StringToSign>AWS4-HMAC-SHA256\n20261121T060000Z</StringToSign><SignatureProvided>{signature}\
             </SignatureProvided><StringToSignBytes>41 57 53 34</StringToSignBytes><CanonicalRequest>GET\n/\nacl=\n\
             x-amz-security-token:{token}\n</CanonicalRequest><CanonicalRequestBytes>47 45 54</CanonicalRequestBytes>\
             <RequestId>R1</RequestId></Error>"
        ));
        assert_clean(&got);
        let body = Body::parse(got.as_bytes());
        let names: Vec<&str> = body.xml().unwrap().children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Code", "Message", "RequestId"], "{got}");
        assert_eq!(body.xml().unwrap().text_of("Code"), Some("SignatureDoesNotMatch"));
        assert!(
            got.contains("The request signature we calculated does not match."),
            "{got}"
        );
    }

    #[test]
    fn s3_loses_the_expired_token_it_repeats() {
        let got = clean(&format!(
            "<Error><Code>ExpiredToken</Code><Message>The provided token has expired.</Message><Token-0>{}</Token-0>\
             </Error>",
            token()
        ));
        assert_clean(&got);
        let error = "<Error><Code>ExpiredToken</Code><Message>The provided token has expired.</Message></Error>";
        assert!(got.ends_with(error), "{got}");
    }

    #[test]
    fn a_json_message_keeps_its_words_without_the_credentials_in_it() {
        let got = clean(
            &serde_json::json!({
                "__type": "InvalidSignatureException",
                "message": format!(
                    "The request signature we calculated does not match.\n\nThe Canonical String should have been\n'POST\n/\n\n\
                     x-amz-date:20261121T060000Z\nx-amz-security-token:{}\n' with Credential={KEY}/20261121, Signature={}",
                    token(),
                    "ab".repeat(32)
                ),
            })
            .to_string(),
        );
        assert_clean(&got);
        let answer: Value = serde_json::from_str(&got).unwrap();
        assert_eq!(answer["__type"], "InvalidSignatureException");
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with("The request signature we calculated does not match."));
        assert!(message.contains("x-amz-security-token:[removed]\n"), "{message}");
    }

    #[test]
    fn a_credential_in_an_attribute_a_list_or_percent_encoded_goes_too() {
        let token = token();
        assert_clean(&clean(&format!(
            "<Error key=\"{KEY}\"><Code>X</Code><M>{SECRET}</M></Error>"
        )));
        assert_clean(&clean(&format!(r#"{{"code":"X","errors":[{{"detail":"{SECRET}"}}]}}"#)));
        assert_clean(&clean(&format!(
            r#"{{"code":"X","url":"https://h/?t={}"}}"#,
            encode_label(&token)
        )));
        // Another's key, not the one that signed.
        assert!(!clean(r#"{"message":"no such key AKIAIOSFODNN7EXAMPLE"}"#).contains("AKIA"));
    }

    #[test]
    fn an_answer_that_is_neither_xml_nor_json_goes_whole() {
        assert_eq!(clean(&format!("<html>denied {}", token())), ALL_REMOVED);
        assert_eq!(clean("<Error><CanonicalRequest>47 45"), ALL_REMOVED);
        assert_eq!(
            clean(&format!(r#"{{"code":"X","{KEY}":1}}"#)),
            ALL_REMOVED,
            "a JSON key"
        );
        assert_clean(&clean(&format!("<Error><!-- {KEY} --><Code>X</Code></Error>")));
    }

    #[test]
    fn an_answer_without_credentials_is_recorded_byte_for_byte() {
        for text in [
            "",
            "Service Unavailable",
            "<?xml version='1.0'?>\n<Error >\n <Code>AccessDenied</Code><Message>User: \
             arn:aws:sts::111122223333:assumed-role/x/y is not authorized to perform: s3:GetBucketAcl</Message></Error>",
            r#"{ "__type" : "ExpiredTokenException", "message" : "The security token included in the request is expired" }"#,
        ] {
            assert_eq!(clean(text), text);
        }
    }
}
