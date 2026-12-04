//! What a start asks of the app: maybe a page, maybe an action of that
//! page, and the tokens that let the window come to the front.
//!
//! Everything here can come from another process over the bus, so each
//! string is checked and bounded before it becomes a value. Unknown
//! platform data keys are ignored, as the specification asks.

#[cfg(test)]
mod tests;

use toolbox_plan::{ActionName, PageName};

const OPEN_PAGE: &str = "open-page";

// The keys of `platform_data` this app reads, after the Desktop Entry
// specification's D-Bus activation section.
const ACTIVATION_TOKEN: &str = "activation-token";
const DESKTOP_STARTUP_ID: &str = "desktop-startup-id";

/// Real tokens are a few dozen bytes. The bound keeps a hostile caller
/// from parking megabytes in the app.
const TOKEN_MAX: usize = 1024;

/// An activation token (Wayland) or a startup id (X11): opaque, visible
/// ASCII without spaces.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

/// A page to show, and maybe an action of it. An action alone would act on
/// whatever page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub page: PageName,
    pub action: Option<ActionName>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Activation {
    pub open: Option<Open>,
    /// `XDG_ACTIVATION_TOKEN`, for `xdg_activation_v1` on Wayland.
    pub token: Option<Token>,
    /// `DESKTOP_STARTUP_ID`, for the X11 startup notification.
    pub startup_id: Option<Token>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Call<'a> {
    Activate,
    ActivateAction {
        name: &'static str,
        parameters: Vec<&'a str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("Garuda Toolbox has no such action")]
    UnknownAction,
    #[error("the action wants a page name and maybe an action name")]
    BadParameter,
}

/// Text that is no token: empty, too long, or with a space or a character
/// past visible ASCII.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not an activation token")]
pub struct InvalidTokenError;

impl TryFrom<String> for Token {
    type Error = InvalidTokenError;

    fn try_from(text: String) -> Result<Self, InvalidTokenError> {
        if Self::is_token(&text) {
            Ok(Self(text))
        } else {
            Err(InvalidTokenError)
        }
    }
}

impl Token {
    /// For a token the bus lends, which is copied only once checked.
    pub fn new(text: &str) -> Option<Self> {
        Self::is_token(text).then(|| Self(text.to_owned()))
    }

    fn is_token(text: &str) -> bool {
        (1..=TOKEN_MAX).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The token lets whoever has it take the focus, so the log shows only
/// that there is one.
impl core::fmt::Debug for Token {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Token({} bytes)", self.0.len())
    }
}

impl Activation {
    pub fn from_env(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let token = |key: &str| Token::try_from(lookup(key)?).ok();

        Self {
            token: token("XDG_ACTIVATION_TOKEN"),
            startup_id: token("DESKTOP_STARTUP_ID"),
            ..Self::default()
        }
    }

    /// # Errors
    ///
    /// An unknown action or parameters that name no page.
    pub fn from_action(name: &str, parameters: &[&str]) -> Result<Self, ActionError> {
        if name != OPEN_PAGE {
            return Err(ActionError::UnknownAction);
        }

        let (page, action) = match parameters {
            [page] => (page, None),
            [page, action] => (page, Some(action)),
            _ => return Err(ActionError::BadParameter),
        };

        let open = Open {
            page: PageName::new(*page).map_err(|_invalid| ActionError::BadParameter)?,
            action: action
                .map(|action| ActionName::new(*action))
                .transpose()
                .map_err(|_invalid| ActionError::BadParameter)?,
        };

        Ok(Self {
            open: Some(open),
            ..Self::default()
        })
    }

    /// A value that is no string arrives as `None` and is ignored like an unknown key.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub(crate) fn with_platform_data<'a>(
        mut self,
        data: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    ) -> Self {
        for (key, value) in data {
            let token = value.and_then(Token::new);
            match key {
                ACTIVATION_TOKEN => self.token = token.or(self.token),
                DESKTOP_STARTUP_ID => self.startup_id = token.or(self.startup_id),
                _ => {}
            }
        }

        self
    }

    pub(crate) fn platform_data(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [
            (ACTIVATION_TOKEN, self.token.as_ref()),
            (DESKTOP_STARTUP_ID, self.startup_id.as_ref()),
        ]
        .into_iter()
        .filter_map(|(key, token)| token.map(|token| (key, token.as_str())))
    }

    pub fn call(&self) -> Call<'_> {
        let Some(open) = &self.open else {
            return Call::Activate;
        };

        let mut parameters = vec![open.page.as_str()];
        parameters.extend(open.action.as_ref().map(ActionName::as_str));

        Call::ActivateAction {
            name: OPEN_PAGE,
            parameters,
        }
    }
}
