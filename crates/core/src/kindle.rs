//! Send to Kindle: validation gates and SMTP delivery.

use crate::error::{CoreError, Result};
use crate::types::KindleSettings;
use crate::util;
use lettre::message::{header::ContentType, Attachment, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use std::fs;
use std::path::Path;

/// Formats Amazon's Send to Kindle service accepts.
pub const ALLOWED_FORMATS: [&str; 4] = ["epub", "pdf", "docx", "txt"];

/// Default attachment size ceiling: 25 MiB, the common mail-provider limit.
pub const DEFAULT_MAX_BYTES: u64 = 25 * 1024 * 1024;

/// Refuse a file type Kindle does not accept, naming what it does accept.
pub fn check_format(ext: &str) -> Result<()> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if ALLOWED_FORMATS.contains(&ext.as_str()) {
        Ok(())
    } else {
        Err(CoreError::UnsupportedFormat(format!(
            "Kindle accepts EPUB, PDF, DOCX and TXT files; .{ext} is not supported"
        )))
    }
}

/// Refuse a file whose size is over the configured ceiling.
pub fn check_size(bytes: u64, limit: u64) -> Result<()> {
    if bytes > limit {
        Err(CoreError::TooLarge { size: bytes, limit })
    } else {
        Ok(())
    }
}

/// Check that the Kindle address and SMTP fields are present and plausible.
pub fn validate_settings(s: &KindleSettings) -> Result<()> {
    let addr = s.kindle_address.trim();
    if addr.is_empty() {
        return Err(CoreError::InvalidSettings(
            "Kindle address is required".to_string(),
        ));
    }
    if !addr.to_ascii_lowercase().ends_with("@kindle.com") {
        return Err(CoreError::InvalidSettings(
            "Kindle address must end in @kindle.com".to_string(),
        ));
    }
    if s.smtp_host.trim().is_empty() {
        return Err(CoreError::InvalidSettings(
            "SMTP host is required".to_string(),
        ));
    }
    if s.smtp_port == 0 {
        return Err(CoreError::InvalidSettings(
            "SMTP port must be between 1 and 65535".to_string(),
        ));
    }
    if s.smtp_user.trim().is_empty() {
        return Err(CoreError::InvalidSettings(
            "SMTP username is required".to_string(),
        ));
    }
    Ok(())
}

/// A message ready to hand to a mail transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub to: String,
    pub from: String,
    pub filename: String,
    pub bytes: Vec<u8>,
}

/// Mail transport abstraction so tests never touch the network.
pub trait Mailer {
    fn send(&self, mail: &Outgoing) -> Result<()>;
    /// Verify the server is reachable and the credentials authenticate.
    fn test_connection(&self) -> Result<()>;
}

/// Sends through the user's SMTP relay with implicit TLS (port 465) or STARTTLS.
pub struct SmtpMailer {
    settings: KindleSettings,
    password: String,
}

impl SmtpMailer {
    /// Build a mailer with the given settings and SMTP password.
    pub fn new(settings: KindleSettings, password: String) -> Self {
        Self { settings, password }
    }
}

impl Mailer for SmtpMailer {
    fn send(&self, mail: &Outgoing) -> Result<()> {
        // Error messages never echo addresses, usernames or passwords.
        let from = mail.from.parse().map_err(|_| {
            CoreError::Smtp("SMTP username is not a valid email address".to_string())
        })?;
        let to = mail.to.parse().map_err(|_| {
            CoreError::Smtp("Kindle address is not a valid email address".to_string())
        })?;
        let content_type = ContentType::parse("application/octet-stream")
            .map_err(|_| CoreError::Smtp("could not build the message".to_string()))?;
        let attachment =
            Attachment::new(mail.filename.clone()).body(mail.bytes.clone(), content_type);
        let email = Message::builder()
            .from(from)
            .to(to)
            .subject(format!("Send to Kindle: {}", mail.filename))
            .multipart(
                MultiPart::mixed()
                    .singlepart(SinglePart::plain("Sent from Calibre Lite.".to_string()))
                    .singlepart(attachment),
            )
            .map_err(|_| CoreError::Smtp("could not build the message".to_string()))?;

        let transport = self.build_transport()?;
        transport.send(&email).map_err(|e| map_smtp_error(&e))?;
        Ok(())
    }

    fn test_connection(&self) -> Result<()> {
        let transport = self.build_transport()?;
        transport
            .test_connection()
            .map_err(|e| map_smtp_error(&e))?;
        Ok(())
    }
}

impl SmtpMailer {
    fn build_transport(&self) -> Result<SmtpTransport> {
        let builder = if self.settings.smtp_port == 465 {
            SmtpTransport::relay(&self.settings.smtp_host)
        } else {
            SmtpTransport::starttls_relay(&self.settings.smtp_host)
        }
        .map_err(|_| {
            CoreError::Smtp("could not configure SMTP — check the host name and port".to_string())
        })?;
        Ok(builder
            .port(self.settings.smtp_port)
            .credentials(Credentials::new(
                self.settings.smtp_user.clone(),
                self.password.clone(),
            ))
            .build())
    }
}

/// Turn a lettre transport error into a message that never contains the password.
fn map_smtp_error(err: &lettre::transport::smtp::Error) -> CoreError {
    CoreError::Smtp(friendly_smtp_message(&err.to_string()))
}

/// Classify an SMTP error string into a fixed, user-facing message.
///
/// The raw server response is deliberately dropped: it can echo the username,
/// address or other details the UI must not show.
pub fn friendly_smtp_message(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("authentication")
        || lower.contains("535")
        || lower.contains("credentials")
        || lower.contains("auth")
    {
        "SMTP authentication failed — check your username and app password".to_string()
    } else if lower.contains("connect")
        || lower.contains("dns")
        || lower.contains("timeout")
        || lower.contains("tls")
        || lower.contains("handshake")
    {
        "could not connect to the SMTP server — check the host, port and network".to_string()
    } else if lower.contains("recipient") || lower.contains("mailbox") {
        "the mail server rejected the Kindle address".to_string()
    } else {
        "sending failed — the mail server rejected the message".to_string()
    }
}

/// Gate order: format, size, settings, then read bytes and hand to the mailer.
pub fn send_to_kindle(
    mailer: &dyn Mailer,
    settings: &KindleSettings,
    file: &Path,
    ext: &str,
    size_limit: u64,
) -> Result<()> {
    check_format(ext)?;
    validate_settings(settings)?;
    let meta = fs::metadata(file).map_err(|_| CoreError::not_found(file))?;
    check_size(meta.len(), size_limit)?;
    let bytes = fs::read(file).map_err(|_| CoreError::not_found(file))?;
    let filename = util::file_name_of(file);
    let mail = Outgoing {
        to: settings.kindle_address.trim().to_string(),
        from: settings.smtp_user.trim().to_string(),
        filename,
        bytes,
    };
    mailer.send(&mail)
}
