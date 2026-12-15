//! Credentials from the standard AWS chain (environment, profiles, SSO, instance and container roles, web identity),
//! and roles assumed from them in other accounts. This is AWS's own `aws-config`; nothing here reaches qloudpulse.

use crate::access::OwnCredentials;
use anyhow::{Context, Result};
use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_credential_types::Credentials;
use aws_credential_types::provider::ProvideCredentials;

/// Where credentials come from: the chain and STS ([`CredentialSource::new`]), or a test's stand-in.
pub trait Roles: Send + Sync {
    /// The chain's own credentials.
    fn ambient(&self) -> Result<Credentials>;
    /// Credentials for `role_arn`, assumed with `from` (role chaining, as from an organization's hub role), or with
    /// the chain's own credentials when `from` is `None`.
    fn assume(&self, from: Option<&Credentials>, role_arn: &str, external_id: Option<&str>) -> Result<Credentials>;
}

pub struct CredentialSource {
    roles: Box<dyn Roles>,
}

/// The real one: the standard chain, and STS through `aws-config`.
struct Chain {
    runtime: tokio::runtime::Runtime,
    config: SdkConfig,
}

impl CredentialSource {
    /// `profile`: an AWS profile name, or the chain's default. `region`: where STS is called.
    pub fn new(profile: Option<&str>, region: &str) -> Result<CredentialSource> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("async runtime")?;
        // rustls on aws-lc, as ureq is, for IMDS, SSO and STS: the only HTTP aws-config makes.
        let http = aws_smithy_http_client::Builder::new()
            .tls_provider(aws_smithy_http_client::tls::Provider::Rustls(
                aws_smithy_http_client::tls::rustls_provider::CryptoMode::AwsLc,
            ))
            .build_https();
        let mut loader = aws_config::defaults(BehaviorVersion::latest())
            .region(Region::new(region.to_string()))
            .http_client(http);
        if let Some(profile) = profile {
            loader = loader.profile_name(profile);
        }
        let config = runtime.block_on(loader.load());
        Ok(CredentialSource::from_roles(Box::new(Chain { runtime, config })))
    }

    /// Credentials from `roles` instead of the chain: for tests, which answer without AWS.
    pub fn from_roles(roles: Box<dyn Roles>) -> CredentialSource {
        CredentialSource { roles }
    }

    /// The chain's own credentials.
    pub fn ambient(&self) -> Result<Credentials> {
        self.roles.ambient()
    }

    /// Credentials for `role_arn`, assumed with the chain's credentials. The session name shows in CloudTrail.
    pub fn assume(&self, role_arn: &str, external_id: Option<&str>) -> Result<Credentials> {
        self.roles.assume(None, role_arn, external_id)
    }

    /// Credentials for `role_arn`, assumed with `from`: a member account's role, from the organization's hub role.
    /// A chained session lasts at most an hour, which one cycle does not reach.
    pub fn assume_from(&self, from: &Credentials, role_arn: &str) -> Result<Credentials> {
        self.roles.assume(Some(from), role_arn, None)
    }
}

impl Roles for Chain {
    fn ambient(&self) -> Result<Credentials> {
        let provider = self
            .config
            .credentials_provider()
            .context("no AWS credentials found in the standard chain")
            .context(OwnCredentials)?;
        self.runtime
            .block_on(provider.provide_credentials())
            .context(OwnCredentials)
    }

    fn assume(&self, from: Option<&Credentials>, role_arn: &str, external_id: Option<&str>) -> Result<Credentials> {
        let mut builder = aws_config::sts::AssumeRoleProvider::builder(role_arn)
            .session_name("qloudpulse-collect")
            .configure(&self.config);
        if let Some(id) = external_id {
            builder = builder.external_id(id);
        }
        // The client's own credentials are read first, so that their failing is not taken for the role's.
        let from = match from {
            Some(from) => from.clone(),
            None => self.ambient()?,
        };
        let provider = self.runtime.block_on(builder.build_from_provider(from));
        self.runtime
            .block_on(provider.provide_credentials())
            .with_context(|| format!("assuming {role_arn}"))
    }
}

#[cfg(test)]
mod tests {
    /// ureq and aws-config both speak TLS through rustls on aws-lc. A dependency update that brings ring back, or
    /// moves one of them to it, would put two TLS stacks in the binary without a line of this code changing.
    #[test]
    fn the_binary_has_one_tls_stack() {
        // What rustls itself depends on. A [[package]] for ring stays in the lock file whatever is built, since
        // rustls-webpki names it in a weak feature (`ring?/alloc`).
        let lock: toml::Table = include_str!("../../Cargo.lock").parse().unwrap();
        let packages = lock["package"].as_array().unwrap();
        let rustls: Vec<_> = packages
            .iter()
            .filter(|p| p["name"].as_str() == Some("rustls"))
            .collect();
        assert_eq!(rustls.len(), 1, "one rustls");
        let dependencies = rustls[0]["dependencies"].as_array().unwrap();
        let providers: Vec<&str> = dependencies
            .iter()
            .filter_map(|d| d.as_str())
            .filter(|d| ["aws-lc-rs", "ring"].contains(d))
            .collect();
        assert_eq!(
            providers,
            ["aws-lc-rs"],
            "cargo tree -i ring says what brings ring back"
        );
    }
}
