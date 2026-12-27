//! Why a server or a game says no (`PROTOCOL.md`, Error codes). A code travels
//! as its text, which never changes.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::parts::Text;
use super::values::{Methods, PackId, Versions};

/// Declares a set of codes, each with its text.
macro_rules! codes {
    ($($(#[$about:meta])* $name:ident { $($code:ident = $text:literal,)* })*) => {$(
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($code,)* }

        impl $name {
            /// Every code.
            pub const ALL: &'static [$name] = &[$($name::$code,)*];

            /// The text that stands for it.
            pub fn text(self) -> &'static str {
                match self { $($name::$code => $text,)* }
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                to.serialize_str(self.text())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                match <&str>::deserialize(from)? {
                    $($text => Ok($name::$code),)*
                    _ => Err(D::Error::custom("an error code is unknown")),
                }
            }
        }
    )*};
}

codes! {
    /// Why a connection is refused or ends.
    ErrorCode {
        Version = "version",
        Password = "password",
        SignInRequired = "sign_in_required",
        SignInFailed = "sign_in_failed",
        SignInExpired = "sign_in_expired",
        NameInvalid = "name_invalid",
        NameInUse = "name_in_use",
        NameTaken = "name_taken",
        Full = "full",
        NotAllowed = "not_allowed",
        Banned = "banned",
        Kicked = "kicked",
        PackMissing = "pack_missing",
        PackFailed = "pack_failed",
        ContentDiffers = "content_differs",
        BadMessage = "bad_message",
        TooFast = "too_fast",
        TooSlow = "too_slow",
        Timeout = "timeout",
        Stopping = "stopping",
        HostLeft = "host_left",
        Closed = "closed",
        Internal = "internal",
    }

    /// Why an action is denied.
    DenyCode {
        Reach = "reach",
        Gone = "gone",
        NoItem = "no_item",
        NoRoom = "no_room",
        Permission = "permission",
        Mode = "mode",
        NotNow = "not_now",
    }
}

/// What a refusal says besides its code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Details {
    Nothing,
    /// The versions of the server.
    Versions(Versions),
    /// The ways to sign in.
    Methods(Methods),
    /// The reason, in the server's own words.
    Reason(Text<1024>),
    /// The pack it is about.
    Pack(PackId),
}

/// The server does not take the player in. The details fit the code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "(ErrorCode, Details)", into = "(ErrorCode, Details)")]
pub struct Refused {
    code: ErrorCode,
    details: Details,
}

impl Refused {
    /// A refusal, if `details` are those of `code`.
    pub fn new(code: ErrorCode, details: Details) -> Option<Self> {
        use ErrorCode::*;
        let fit = match code {
            Version => matches!(details, Details::Versions(_)),
            SignInRequired | SignInFailed | SignInExpired => {
                matches!(details, Details::Methods(_))
            }
            Full | NotAllowed | Banned | Kicked => {
                matches!(details, Details::Reason(_) | Details::Nothing)
            }
            PackMissing | PackFailed | ContentDiffers => {
                matches!(details, Details::Pack(_) | Details::Nothing)
            }
            Password | NameInvalid | NameInUse | NameTaken | BadMessage | TooFast | TooSlow
            | Timeout | Stopping | HostLeft | Closed | Internal => {
                matches!(details, Details::Nothing)
            }
        };
        fit.then_some(Self { code, details })
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn details(&self) -> &Details {
        &self.details
    }
}

impl TryFrom<(ErrorCode, Details)> for Refused {
    type Error = &'static str;

    fn try_from((code, details): (ErrorCode, Details)) -> Result<Self, Self::Error> {
        Self::new(code, details).ok_or("the details do not fit the error code")
    }
}

impl From<Refused> for (ErrorCode, Details) {
    fn from(refused: Refused) -> Self {
        (refused.code, refused.details)
    }
}

#[cfg(test)]
impl super::sample::Sample for Refused {
    fn sample(dice: &mut super::sample::Dice) -> Self {
        loop {
            let details = match dice.below(5) {
                0 => Details::Nothing,
                1 => Details::Versions(Versions::sample(dice)),
                2 => Details::Methods(Methods::sample(dice)),
                3 => Details::Reason(Text::sample(dice)),
                _ => Details::Pack(Text::sample(dice)),
            };
            if let Some(refused) = Self::new(ErrorCode::sample(dice), details) {
                return refused;
            }
        }
    }
}
