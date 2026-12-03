#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Pass,
    Allow,
    Rewrite,
    Ask,
    Deny,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pass => "pass",
            Kind::Allow => "allow",
            Kind::Rewrite => "rewrite",
            Kind::Ask => "ask",
            Kind::Deny => "deny",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub kind: Kind,
    pub step: &'static str,
    pub reason: String,
    pub command: Option<String>,
}

impl Decision {
    pub fn pass() -> Decision {
        Decision {
            kind: Kind::Pass,
            step: "",
            reason: String::new(),
            command: None,
        }
    }

    pub fn allow(step: &'static str, reason: impl Into<String>) -> Decision {
        Decision {
            kind: Kind::Allow,
            step,
            reason: reason.into(),
            command: None,
        }
    }

    pub fn deny(step: &'static str, reason: impl Into<String>) -> Decision {
        Decision {
            kind: Kind::Deny,
            step,
            reason: reason.into(),
            command: None,
        }
    }

    pub fn ask(step: &'static str, reason: impl Into<String>) -> Decision {
        Decision {
            kind: Kind::Ask,
            step,
            reason: reason.into(),
            command: None,
        }
    }

    pub fn rewrite(command: String) -> Decision {
        Decision {
            kind: Kind::Rewrite,
            step: "G3",
            reason: "cervello runs as the installed program".to_string(),
            command: Some(command),
        }
    }
}

pub fn combine(found: Vec<Decision>) -> Decision {
    let rewrite = found.iter().find_map(|decision| decision.command.clone());
    let first_strongest =
        |best: Decision, next: Decision| if next.kind > best.kind { next } else { best };
    let Some(mut strongest) = found.into_iter().reduce(first_strongest) else {
        return Decision::pass();
    };
    if strongest.kind == Kind::Ask {
        strongest.command = rewrite;
    }
    strongest
}
