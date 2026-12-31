//! The fluids project's catalog: which fluid experiments exist.
//!
//! A fluid experiment is not a [`Scene`](crate::core::scene::Scene): it is a grid of water in
//! metres, run by its own app setup in `main.rs` (see [`crate::projects::launch`]). Its numbers
//! continue the interstellar catalog's, so `experiment_11` is the first, and a command line names
//! either kind the same way.

/// Which fluid experiment to run.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum FluidExperimentId {
    /// Water in a stream between banks, round boulders and over a ledge.
    Stream,
    /// A shallow creek over gravel: pools and riffles, bars, a waterfall, a rock step, a narrows, boulders.
    Creek,
    /// Wind past a shape: air through a box round a cylinder, sphere, block, wing or car.
    Gas,
    /// A fusion reactor: a tokamak's plasma, held by its field and burning.
    Reactor,
}

impl FluidExperimentId {
    /// Every fluid experiment, in catalog order.
    pub const ALL: [Self; 4] = [Self::Stream, Self::Creek, Self::Gas, Self::Reactor];

    /// The canonical slug, numbered after the interstellar experiments.
    #[inline]
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Stream => "experiment_11",
            Self::Creek => "experiment_12",
            Self::Gas => "experiment_13",
            Self::Reactor => "experiment_14",
        }
    }

    /// Short human label, for the menu and `--list`.
    #[inline]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Stream => "Water in a stream",
            Self::Creek => "A shallow creek",
            Self::Gas => "Gas past a shape",
            Self::Reactor => "A fusion reactor",
        }
    }

    /// One line on what the experiment does and what to watch for.
    #[inline]
    pub fn description(&self) -> &'static str {
        match self {
            Self::Stream => {
                "A stream 60 m long between eroded banks, as the shallow-water equations: the water \
                 parts round boulders, backs up behind a ledge of rock, pours over it, and stands \
                 up in a hydraulic jump below."
            }
            Self::Creek => {
                "A creek ankle- to knee-deep, 100 m down a gravel bed: it parts round \
                 boulders, leaves bars dry inside its bends, falls from a cliff into a pool, and \
                 spills over a step of rock and through a narrows."
            }
            Self::Gas => {
                "Air blowing through a box past a shape, by the lattice Boltzmann method on the \
                 GPU: a cylinder sheds a Kármán vortex street, and the drag, the lift and the \
                 shedding frequency are measured. Also a sphere, a block, a wing and a car."
            }
            Self::Reactor => {
                "ITER cut open: heat its plasma till it burns. Every ion follows its own path in the \
                 magnetic field; fusion throws out a neutron, which leaves, and a helium nucleus, which \
                 the field keeps. Turn the heating, the fuel and the field, and watch the power."
            }
        }
    }

    /// Accepted alternatives to [`slug`](Self::slug) on a command line.
    #[inline]
    pub fn aliases(&self) -> &'static [&'static str] {
        match self {
            Self::Stream => &["11", "stream", "water"],
            Self::Creek => &["12", "creek", "brook"],
            Self::Gas => &["13", "gas", "wind"],
            Self::Reactor => &["14", "reactor", "fusion", "tokamak"],
        }
    }

    /// Whether `token` names this experiment: its slug or an alias, case and surrounding space
    /// ignored, as the interstellar catalog's `ExperimentId::matches` does.
    pub fn matches(&self, token: &str) -> bool {
        let token = token.trim().to_ascii_lowercase();
        token == self.slug() || self.aliases().contains(&token.as_str())
    }

    /// The fluid experiment `token` names, if any.
    pub fn find(token: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.matches(token))
    }
}
