//! A demo's script: a line for each thing done, with the second it is done at.
//!
//! ```text
//! # A comment.
//! warm 4                          seconds before the film, for models and shaders to load; what is
//!                                 done at a time below 0 is done in them
//! 0    say The solar system       a caption, until the next; `say` alone takes it away
//! 0    view Saturn 30 -10 6 0     look at a body from yaw, pitch and so many radii, over seconds
//! 5    view 0,1,0 30 -10 20 3     the same round a point, from so many units
//! 5    drift 4                    turn round it, degrees a second, until the next view
//! 8    key KeyH                   press a key
//! 8    hold KeyW 2                hold it for seconds
//! 9    move 960 540 1             bring the pointer to a pixel over seconds
//! 10   click                      press and let go
//! 10   drag 1200 540 2            press, bring it there, let go
//! 12   wheel -3                   turn the wheel
//! 12   camera free                leave the camera to the app
//! 40   end
//! ```

/// One thing a script does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Show a caption; an empty one shows none.
    Say(String),
    /// Look at something from an angle and a distance, getting there over `seconds`.
    View {
        /// A body's name, or nothing for a point.
        body: Option<String>,
        /// The point looked at, in the scene's units; a body's own centre is added to it.
        point: [f32; 3],
        yaw_deg: f32,
        pitch_deg: f32,
        /// In the body's radii, or the scene's units round a point.
        distance: f32,
        seconds: f32,
    },
    /// Turn round what is looked at, degrees a second.
    Drift(f32),
    /// Leave the camera to the app.
    FreeCamera,
    /// Hold a key, by Bevy's name for it, for `seconds`; a press is a tenth of one.
    Hold { key: String, seconds: f32 },
    /// Bring the pointer to a pixel over `seconds`.
    Move { to: [f32; 2], seconds: f32 },
    /// Press the left button and let go.
    Click,
    /// Press the left button, bring the pointer to a pixel over `seconds`, let go.
    Drag { to: [f32; 2], seconds: f32 },
    /// Turn the wheel by so many lines.
    Wheel(f32),
}

/// A thing done and when, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub at_s: f32,
    pub action: Action,
}

/// A whole demo.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// Seconds run before the first step, not filmed.
    pub warm_s: f32,
    /// Seconds it lasts.
    pub end_s: f32,
    /// In order.
    pub steps: Vec<Step>,
}

/// A line that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub why: String,
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

fn number(word: Option<&str>, what: &str) -> Result<f32, String> {
    let word = word.ok_or_else(|| format!("{what} is missing"))?;
    word.parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{what} is not a number: `{word}`"))
}

/// What a line of words after its time does; `None` for `end`.
fn action(name: &str, rest: &str) -> Result<Option<Action>, String> {
    let mut words = rest.split_whitespace();
    let mut next = |what: &str| number(words.next(), what);
    Ok(Some(match name {
        "end" => return Ok(None),
        "say" => Action::Say(rest.trim().to_string()),
        "view" => {
            let (what, rest) = rest
                .trim()
                .split_once(char::is_whitespace)
                .ok_or("what to look at is missing")?;
            let parts: Vec<f32> = what.split(',').filter_map(|p| p.parse().ok()).collect();
            let (body, point) = match parts[..] {
                [x, y, z] => (None, [x, y, z]),
                _ => (Some(what.to_string()), [0.0; 3]),
            };
            let mut words = rest.split_whitespace();
            let mut next = |what: &str| number(words.next(), what);
            Action::View {
                body,
                point,
                yaw_deg: next("yaw")?,
                pitch_deg: next("pitch")?,
                distance: next("distance").and_then(|d| match d > 0.0 {
                    true => Ok(d),
                    false => Err("the distance must be more than nothing".into()),
                })?,
                seconds: next("seconds")?,
            }
        }
        "drift" => Action::Drift(next("the rate")?),
        "camera" => Action::FreeCamera,
        "key" => Action::Hold {
            key: rest.trim().to_string(),
            seconds: 0.1,
        },
        "hold" => {
            let (key, seconds) = rest.trim().split_once(' ').ok_or("a key, then seconds")?;
            Action::Hold {
                key: key.to_string(),
                seconds: number(Some(seconds.trim()), "seconds")?,
            }
        }
        "move" => Action::Move {
            to: [next("x")?, next("y")?],
            seconds: next("seconds")?,
        },
        "click" => Action::Click,
        "drag" => Action::Drag {
            to: [next("x")?, next("y")?],
            seconds: next("seconds")?,
        },
        "wheel" => Action::Wheel(next("lines")?),
        other => return Err(format!("`{other}` is not something a demo does")),
    }))
}

/// Read a script.
///
/// # Errors
///
/// The first line that cannot be read, a step before the one above it, or no `end`.
pub fn parse(text: &str) -> Result<Script, ScriptError> {
    let mut script = Script {
        warm_s: 0.0,
        end_s: 0.0,
        steps: Vec::new(),
    };
    let mut last = f32::NEG_INFINITY;
    for (index, line) in text.lines().enumerate() {
        let fail = |why: String| ScriptError {
            line: index + 1,
            why,
        };
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if first == "warm" {
            script.warm_s = number(Some(rest.trim()), "seconds").map_err(fail)?;
            continue;
        }
        let at_s = number(Some(first), "the time").map_err(fail)?;
        if at_s < last {
            return Err(fail(format!("{at_s} is before the step above it")));
        }
        last = at_s;
        let rest = rest.trim_start();
        let (name, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        match action(name, rest).map_err(fail)? {
            Some(action) => script.steps.push(Step { at_s, action }),
            None => {
                script.end_s = at_s;
                return Ok(script);
            }
        }
    }
    Err(ScriptError {
        line: text.lines().count(),
        why: "there is no `end`".into(),
    })
}

#[cfg(test)]
#[path = "../../tst/demo/script_tests.rs"]
mod tests;
