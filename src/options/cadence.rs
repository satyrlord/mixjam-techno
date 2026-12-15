//! Advance timing is independent of the selected Voyage.
use super::VisualizerOptions;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartyCadence {
    Semantic,
    #[default]
    Sections,
    Fixed(u32),
}

/// Shared by the Visualizer toolbar and Options page.
pub const PARTY_AUTO_ADVANCE_CHOICES: [(PartyCadence, &str); 5] = [
    (PartyCadence::Semantic, "Semantic"),
    (PartyCadence::Sections, "Each section"),
    (PartyCadence::Fixed(8), "Every 8 bars"),
    (PartyCadence::Fixed(16), "Every 16 bars"),
    (PartyCadence::Fixed(32), "Every 32 bars"),
];

impl PartyCadence {
    pub fn label(self) -> String {
        match self {
            Self::Semantic => "Semantic".into(),
            Self::Sections => "Each section".into(),
            Self::Fixed(bars) => format!("Every {bars} bars"),
        }
    }
}

impl VisualizerOptions {
    pub fn party_auto_advance_cadence(&self) -> PartyCadence {
        if self.party_auto_advance_semantic {
            PartyCadence::Semantic
        } else if self.party_auto_advance_sections {
            PartyCadence::Sections
        } else {
            PartyCadence::Fixed(self.party_auto_advance_bars)
        }
    }

    pub fn set_party_auto_advance_cadence(&mut self, cadence: PartyCadence) {
        self.party_auto_advance_semantic = cadence == PartyCadence::Semantic;
        self.party_auto_advance_sections = cadence == PartyCadence::Sections;
        self.party_auto_advance_bars = match cadence {
            PartyCadence::Fixed(bars) => bars,
            PartyCadence::Semantic | PartyCadence::Sections => 16,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::PartyVoyage;

    #[test]
    fn visualizer_cadence_round_trips_independently_of_voyage() {
        let mut options = VisualizerOptions::default();
        assert_eq!(options.party_auto_advance_cadence(), PartyCadence::Sections);
        for voyage in PartyVoyage::ALL {
            options.party_voyage = voyage;
            for (choice, label) in PARTY_AUTO_ADVANCE_CHOICES {
                options.set_party_auto_advance_cadence(choice);
                let raw = serde_json::to_value(&options).unwrap();
                let saved: VisualizerOptions = serde_json::from_value(raw).unwrap();
                assert_eq!(saved.party_voyage, voyage);
                assert_eq!(saved.party_auto_advance_cadence(), choice);
                assert_eq!(choice.label(), label);
            }
        }
    }

    #[test]
    fn older_visualizer_cadences_do_not_enable_semantic_timing() {
        for (sections, expected) in [
            (true, PartyCadence::Sections),
            (false, PartyCadence::Fixed(12)),
        ] {
            let raw = serde_json::json!({
                "partyAutoAdvanceSections": sections,
                "partyAutoAdvanceBars": 12,
                "partyVoyage": "semantic"
            });
            let saved: VisualizerOptions = serde_json::from_value(raw).unwrap();
            assert_eq!(saved.party_auto_advance_cadence(), expected);
        }
    }
}
