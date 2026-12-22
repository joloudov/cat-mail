//! Account-management tool: adding a password-authenticated IMAP/SMTP account.
//!
//! Only tokens with the highest trust tier (`send_unasked`) may add accounts, and a token
//! limited to specific addresses may only add an account among those addresses.

use catmail_core::{NewAccount, SecretString, Security, ServerConfig, Verify};
use rmcp::RoleServer;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::RequestContext;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Failed, Mail, token_of};
use crate::output::AccountOut;

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SecurityIn {
    /// Implicit TLS from the first byte (IMAP 993, SMTP 465).
    Tls,
    /// Plain connection upgraded with STARTTLS (IMAP 143, SMTP 587).
    StartTls,
    /// Unencrypted connection, for local test servers only.
    Plain,
}

impl From<SecurityIn> for Security {
    fn from(security: SecurityIn) -> Self {
        match security {
            SecurityIn::Tls => Self::Tls,
            SecurityIn::StartTls => Self::StartTls,
            SecurityIn::Plain => Self::Plain,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddAccountParams {
    /// Email address of the account (From address and default login username).
    pub email: String,
    /// Login username for IMAP and SMTP [default: `email`].
    pub username: Option<String>,
    /// Display name used in the From header.
    pub display_name: Option<String>,
    /// Password stored in the system keyring; never written to logs.
    pub password: String,
    /// IMAP server hostname.
    pub imap_host: String,
    /// IMAP port [default: 993 for tls, 143 for starttls/plain].
    pub imap_port: Option<u16>,
    /// IMAP connection security: `tls`, `starttls`, or `plain` [default: tls].
    pub imap_security: Option<SecurityIn>,
    /// SMTP server hostname.
    pub smtp_host: String,
    /// SMTP port [default: 465 for tls, 587 for starttls, 25 for plain].
    pub smtp_port: Option<u16>,
    /// SMTP connection security: `tls`, `starttls`, or `plain` [default: tls].
    pub smtp_security: Option<SecurityIn>,
}

impl AddAccountParams {
    fn new_account(self) -> (NewAccount, SecretString) {
        let imap_security: Security = self.imap_security.unwrap_or(SecurityIn::Tls).into();
        let smtp_security: Security = self.smtp_security.unwrap_or(SecurityIn::Tls).into();
        let username = self.username.unwrap_or_else(|| self.email.clone());
        let password = SecretString::from(self.password);
        let new = NewAccount {
            email: self.email,
            display_name: self.display_name,
            username,
            imap: ServerConfig {
                host: self.imap_host,
                port: self
                    .imap_port
                    .unwrap_or_else(|| imap_security.default_imap_port()),
                security: imap_security,
            },
            smtp: ServerConfig {
                host: self.smtp_host,
                port: self
                    .smtp_port
                    .unwrap_or_else(|| smtp_security.default_smtp_port()),
                security: smtp_security,
            },
        };
        (new, password)
    }
}

#[tool_router(router = account_tools, vis = "pub(super)")]
impl Mail {
    #[tool(
        description = "Adds a password-authenticated IMAP/SMTP account after logging in to \
                       both servers to verify its credentials. Returns the new account like \
                       `list_accounts`. For OAuth accounts use the catmail app or CLI. \
                       Requires the `send_unasked` full-access tier; a token limited to \
                       certain accounts may only add an address on its list.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        ),
        output_schema = rmcp::handler::server::tool::schema_for_output::<AccountOut>()
    )]
    async fn add_account(
        &self,
        Parameters(p): Parameters<AddAccountParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<AccountOut>, Failed> {
        let token =
            token_of(&context).ok_or_else(|| Failed::internal("the request has no token"))?;
        if !token.access.allows(&p.email) {
            return Err(Failed::invalid(format!(
                "this token isn't allowed to add {}",
                p.email
            )));
        }
        let (new, password) = p.new_account();
        let account = self
            .client
            .add_account(new, password, Verify::Login)
            .await?;
        let overview = self.client.overview().await?;
        let out = overview
            .iter()
            .find(|o| o.account.id == account.id)
            .map(AccountOut::from)
            .ok_or_else(|| Failed::internal("the added account wasn't found"))?;
        Ok(Json(out))
    }
}
