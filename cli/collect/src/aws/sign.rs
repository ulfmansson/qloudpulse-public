//! SigV4, with AWS's own signing crate.

use super::transport::HttpRequest;
use anyhow::{Context, Result};
use aws_credential_types::Credentials;
use aws_sigv4::http_request::{PayloadChecksumKind, SignableBody, SignableRequest, SigningSettings, sign};
use aws_sigv4::sign::v4;
use std::time::SystemTime;

/// Adds the SigV4 headers to `request`. S3 also gets `x-amz-content-sha256`, which it requires: signing returns that
/// header with the others (`XAmzSha256`), so it is not added here too, as S3 refuses a request that holds it twice.
pub fn sign_request(
    request: &mut HttpRequest,
    credentials: &Credentials,
    region: &str,
    signing_name: &str,
    time: SystemTime,
) -> Result<()> {
    let mut settings = SigningSettings::default();
    if signing_name == "s3" {
        settings.payload_checksum_kind = PayloadChecksumKind::XAmzSha256;
        settings.uri_path_normalization_mode = aws_sigv4::http_request::UriPathNormalizationMode::Disabled;
        settings.percent_encoding_mode = aws_sigv4::http_request::PercentEncodingMode::Single;
    }
    let identity = credentials.clone().into();
    let params = v4::SigningParams::builder()
        .identity(&identity)
        .region(region)
        .name(signing_name)
        .time(time)
        .settings(settings)
        .build()
        .context("signing parameters")?
        .into();
    let signable = SignableRequest::new(
        &request.method,
        &request.url,
        request.headers.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        SignableBody::Bytes(&request.body),
    )
    .context("request to sign")?;
    let (instructions, _signature) = sign(signable, &params).context("signing")?.into_parts();
    let (headers, query) = instructions.into_parts();
    debug_assert!(query.is_empty(), "header signing adds no query parameters");
    for header in headers {
        request
            .headers
            .push((header.name().to_string(), header.value().to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_authorization_and_date() {
        let mut request = HttpRequest {
            method: "POST".into(),
            url: "https://ec2.eu-west-1.amazonaws.com/".into(),
            headers: vec![(
                "content-type".into(),
                "application/x-www-form-urlencoded; charset=utf-8".into(),
            )],
            body: b"Action=DescribeRegions&Version=2016-11-15".to_vec(),
        };
        let credentials = Credentials::new("AKIDEXAMPLE", "secret", Some("token".into()), None, "test");
        sign_request(&mut request, &credentials, "eu-west-1", "ec2", SystemTime::UNIX_EPOCH).unwrap();
        let names: Vec<&str> = request.headers.iter().map(|(k, _)| k.as_str()).collect();
        assert!(names.contains(&"authorization"), "{names:?}");
        assert!(names.contains(&"x-amz-date"), "{names:?}");
        assert!(names.contains(&"x-amz-security-token"), "{names:?}");
    }
    /// The example `GET` in S3's signing documentation ("Signature Calculations for the Authorization Header"), with
    /// the signature it gives: a header sent or signed twice gives another one.
    #[test]
    fn s3_gets_the_signature_its_documentation_gives() {
        let mut request = HttpRequest {
            method: "GET".into(),
            url: "https://examplebucket.s3.amazonaws.com/test.txt".into(),
            headers: vec![
                ("host".into(), "examplebucket.s3.amazonaws.com".into()),
                ("range".into(), "bytes=0-9".into()),
            ],
            body: vec![],
        };
        let credentials = Credentials::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            None,
            None,
            "test",
        );
        // 20130524T000000Z
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_369_353_600);
        sign_request(&mut request, &credentials, "us-east-1", "s3", time).unwrap();
        let all = |name: &str| -> Vec<&str> {
            let named = request.headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name));
            named.map(|(_, v)| v.as_str()).collect()
        };
        assert_eq!(
            all("x-amz-content-sha256"),
            ["e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"],
            "once, with the hash of an empty body"
        );
        assert_eq!(
            all("authorization"),
            [
                "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
              SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
              Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
            ]
        );
    }
}
