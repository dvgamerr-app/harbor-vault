//! Memory-only personal Signup state shared by the native controller and UI.
use crate::{
    login_challenge::LoginControl,
    registration::{self, MarketingConsent, Registration, Settings, StartResult},
};
use anyhow::{Context, Result, ensure};
use zeroize::Zeroizing;

/// Source warning combinations, independent of whether the password form is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    None,
    Weak,
    Exposed,
    WeakAndExposed,
}
/// The public page state contains no email proof or password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Start,
    CheckEmail,
    Password,
    Confirm(Risk),
    Expired,
    Created,
}
/// Non-secret snapshot used by the auth card after an asynchronous operation.
#[derive(Clone, Debug)]
pub struct View {
    pub address: String,
    pub email: String,
    pub settings: Settings,
    pub step: Step,
}

/// Owned form input, never serialized or exposed through Debug.
pub struct PasswordForm {
    pub password: Zeroizing<String>,
    pub confirmation: Zeroizing<String>,
    pub hint: Zeroizing<String>,
    pub check_breaches: bool,
}
struct Pending {
    password: Zeroizing<String>,
    hint: Zeroizing<String>,
}
enum Phase {
    Start,
    CheckEmail,
    Password(Registration),
    Ready {
        registration: Registration,
        pending: Pending,
        risk: Risk,
    },
    Expired,
    Created,
}
pub(crate) struct Flow {
    address: String,
    email: String,
    settings: Settings,
    phase: Phase,
}
pub(crate) struct Credentials {
    pub address: String,
    pub email: String,
    pub password: Zeroizing<String>,
}
impl Flow {
    pub fn load(address: &str) -> Result<Self> {
        let settings = Settings::fetch(address)?;
        Ok(Self {
            address: address.into(),
            email: String::new(),
            settings,
            phase: Phase::Start,
        })
    }
    pub fn view(&self) -> View {
        View {
            address: self.address.clone(),
            email: self.email.clone(),
            settings: self.settings,
            step: match &self.phase {
                Phase::Start => Step::Start,
                Phase::CheckEmail => Step::CheckEmail,
                Phase::Password(_) => Step::Password,
                Phase::Ready { risk, .. } => Step::Confirm(*risk),
                Phase::Expired => Step::Expired,
                Phase::Created => Step::Created,
            },
        }
    }
    pub fn start(&mut self, email: &str, name: &str, marketing: MarketingConsent) -> Result<()> {
        ensure!(
            matches!(self.phase, Phase::Start | Phase::CheckEmail),
            "Return to the signup start page first"
        );
        ensure!(
            !self.settings.disabled,
            "Account registration is disabled on this server"
        );
        let result = registration::start(
            &self.address,
            email,
            name,
            if self.settings.self_hosted {
                MarketingConsent::Declined
            } else {
                marketing
            },
        )?;
        self.email = email.into();
        self.phase = match result {
            StartResult::CheckEmail => Phase::CheckEmail,
            StartResult::Finish(registration) => Phase::Password(registration),
        };
        Ok(())
    }
    pub fn verify(&mut self, link: &str) -> Result<()> {
        let link = registration::VerificationLink::parse(&self.address, link)?;
        self.verify_link(link)
    }
    pub fn verify_link(&mut self, link: registration::VerificationLink) -> Result<()> {
        ensure!(
            matches!(
                self.phase,
                Phase::Start | Phase::CheckEmail | Phase::Expired
            ),
            "Return to the email verification page first"
        );
        ensure!(
            link.address() == self.address,
            "Verification environment changed"
        );
        let result = link.verify();
        match result {
            Ok(registration) => {
                self.email = registration.email().into();
                self.phase = Phase::Password(registration);
                Ok(())
            }
            Err(error) => {
                if error.is::<registration::LinkExpired>() {
                    self.phase = Phase::Expired;
                }
                Err(error)
            }
        }
    }
    pub fn back(&mut self) -> Result<()> {
        ensure!(
            !matches!(self.phase, Phase::Created),
            "Account already created. Sign in to continue"
        );
        self.phase = match std::mem::replace(&mut self.phase, Phase::Start) {
            Phase::Ready { registration, .. } => Phase::Password(registration),
            _ => Phase::Start,
        };
        Ok(())
    }
    pub fn prepare(&mut self, form: PasswordForm, control: &LoginControl) -> Result<bool> {
        ensure!(
            matches!(self.phase, Phase::Password(_)),
            "Open the password form first"
        );
        registration::validate_password_form(&form.password, &form.confirmation, Some(&form.hint))?;
        control.check()?;
        let score = registration::password_strength(&form.password, &self.email)?
            .context("Password strength is unavailable")?;
        let exposed = form.check_breaches && registration::password_breaches(&form.password)? > 0;
        control.check()?;
        let risk = match (score < 3, exposed) {
            (false, false) => Risk::None,
            (true, false) => Risk::Weak,
            (false, true) => Risk::Exposed,
            (true, true) => Risk::WeakAndExposed,
        };
        let Phase::Password(registration) = std::mem::replace(&mut self.phase, Phase::Start) else {
            unreachable!("Password stage checked before assessment")
        };
        self.phase = Phase::Ready {
            registration,
            pending: Pending {
                password: form.password,
                hint: form.hint,
            },
            risk,
        };
        Ok(risk != Risk::None)
    }
    pub fn finish(&mut self, control: &LoginControl) -> Result<Credentials> {
        let Phase::Ready {
            registration,
            pending,
            ..
        } = &self.phase
        else {
            anyhow::bail!("No assessed signup password is ready")
        };
        control.check()?;
        if let Err(error) = registration.finish(&pending.password, Some(&pending.hint)) {
            if error.is::<registration::LinkExpired>() {
                self.phase = Phase::Expired;
            }
            return Err(error);
        }
        let Phase::Ready { pending, .. } = std::mem::replace(&mut self.phase, Phase::Created)
        else {
            unreachable!("Ready stage retained during registration")
        };
        control.check()?;
        Ok(Credentials {
            address: self.address.clone(),
            email: self.email.clone(),
            password: pending.password,
        })
    }
}
