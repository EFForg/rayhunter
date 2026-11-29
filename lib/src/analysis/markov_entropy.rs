use std::collections::HashMap;

use chrono::{DateTime, FixedOffset};

use super::analyzer::{Analyzer, AnalyzerMetadata, Event, EventType};
use super::information_element::{InformationElement, LteInformationElement};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RrcNasState {
    DlCcch,
    DlDcch,
    UlCcch,
    UlDcch,
    BcchBch,
    BcchDlSch,
    Pcch,
    Nas,
    Other,
}

impl RrcNasState {
    const COUNT: usize = 9;

    fn from_lte_ie(ie: &LteInformationElement) -> Self {
        match ie {
            LteInformationElement::DlCcch(_) => Self::DlCcch,
            LteInformationElement::DlDcch(_) => Self::DlDcch,
            LteInformationElement::UlCcch(_) => Self::UlCcch,
            LteInformationElement::UlDcch(_) => Self::UlDcch,
            LteInformationElement::BcchBch(_) => Self::BcchBch,
            LteInformationElement::BcchDlSch(_) => Self::BcchDlSch,
            LteInformationElement::PCCH(_) => Self::Pcch,
            LteInformationElement::NAS(_) => Self::Nas,
            _ => Self::Other,
        }
    }
}

pub struct MarkovRrcEntropyAnalyzer {
    last_state: Option<RrcNasState>,
    transitions: HashMap<(RrcNasState, RrcNasState), u64>,
    outgoing_counts: HashMap<RrcNasState, u64>,
    total_transitions: u64,
    surprisal_threshold_bits: f64,
    min_observations_per_state: u64,
}

impl Default for MarkovRrcEntropyAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkovRrcEntropyAnalyzer {
    pub fn new() -> Self {
        Self {
            last_state: None,
            transitions: HashMap::new(),
            outgoing_counts: HashMap::new(),
            total_transitions: 0,
            // A previously unseen transition must have probability <= 1/16
            // (at least four bits of surprisal) to be considered unusual.
            surprisal_threshold_bits: 4.0,
            min_observations_per_state: 15,
        }
    }

    /// Returns the conditional entropy H(next state | current state), in bits.
    /// Each source state's transition entropy is weighted by its share of all
    /// observed transitions.
    pub fn transition_entropy(&self) -> f64 {
        if self.total_transitions == 0 {
            return 0.0;
        }

        self.outgoing_counts
            .iter()
            .map(|(from, &outgoing_count)| {
                let row_entropy = self
                    .transitions
                    .iter()
                    .filter_map(|(&(source, _), &count)| {
                        (source == *from).then_some(count)
                    })
                    .map(|count| {
                        let probability = count as f64 / outgoing_count as f64;
                        -probability * probability.log2()
                    })
                    .sum::<f64>();
                outgoing_count as f64 / self.total_transitions as f64 * row_entropy
            })
            .sum()
    }

    fn record_transition(
        &mut self,
        from: RrcNasState,
        to: RrcNasState,
    ) -> Option<Event> {
        let prior_outgoing = self.outgoing_counts.get(&from).copied().unwrap_or(0);
        let prior_edge_count = self.transitions.get(&(from, to)).copied().unwrap_or(0);

        *self.transitions.entry((from, to)).or_insert(0) += 1;
        *self.outgoing_counts.entry(from).or_insert(0) += 1;
        self.total_transitions += 1;

        // A new edge is not informative until this source state has enough
        // history. Add-one smoothing avoids treating one observation as a
        // certain probability estimate.
        if prior_edge_count != 0 || prior_outgoing < self.min_observations_per_state {
            return None;
        }

        let probability = 1.0 / (prior_outgoing + RrcNasState::COUNT as u64) as f64;
        let surprisal_bits = -probability.log2();
        if surprisal_bits < self.surprisal_threshold_bits {
            return None;
        }

        Some(Event {
            event_type: EventType::Medium,
            message: format!(
                "Markov RRC/NAS rare transition {:?} -> {:?} (surprisal={:.3} bits, transition entropy={:.3} bits, transitions={})",
                from,
                to,
                surprisal_bits,
                self.transition_entropy(),
                self.total_transitions
            ),
        })
    }
}

impl Analyzer for MarkovRrcEntropyAnalyzer {
    fn metadata() -> AnalyzerMetadata {
        AnalyzerMetadata {
            key: "markov_rrc_entropy".into(),
            default_enabled: false,
            name: "Markov RRC Entropy".into(),
            description: "Experimental LTE RRC/NAS transition-entropy heuristic. Disabled by default; enable it in analyzer settings to evaluate rare transitions.".into(),
            version: 1,
        }
    }

    fn analyze_information_element(
        &mut self,
        ie: &InformationElement,
        _packet_num: usize,
        _timestamp: DateTime<FixedOffset>,
    ) -> Option<Event> {
        let InformationElement::LTE(lte_ie) = ie else {
            return None;
        };

        let state = RrcNasState::from_lte_ie(lte_ie);
        let Some(previous_state) = self.last_state.replace(state) else {
            return None;
        };

        self.record_transition(previous_state, state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_entropy_is_zero_for_deterministic_transitions() {
        let mut analyzer = MarkovRrcEntropyAnalyzer::new();
        for _ in 0..20 {
            analyzer.record_transition(RrcNasState::DlCcch, RrcNasState::UlDcch);
        }

        assert_eq!(analyzer.transition_entropy(), 0.0);
    }

    #[test]
    fn transition_entropy_is_one_bit_for_two_equally_likely_next_states() {
        let mut analyzer = MarkovRrcEntropyAnalyzer::new();
        for _ in 0..10 {
            analyzer.record_transition(RrcNasState::DlCcch, RrcNasState::UlDcch);
            analyzer.record_transition(RrcNasState::DlCcch, RrcNasState::Nas);
        }

        assert!((analyzer.transition_entropy() - 1.0).abs() < f64::EPSILON * 4.0);
    }

    #[test]
    fn novel_transition_is_not_flagged_without_sufficient_source_history() {
        let mut analyzer = MarkovRrcEntropyAnalyzer::new();
        for _ in 0..14 {
            analyzer.record_transition(RrcNasState::DlCcch, RrcNasState::UlDcch);
        }

        assert!(analyzer
            .record_transition(RrcNasState::DlCcch, RrcNasState::Nas)
            .is_none());
    }

    #[test]
    fn sufficiently_unusual_novel_transition_is_flagged_once() {
        let mut analyzer = MarkovRrcEntropyAnalyzer::new();
        for _ in 0..15 {
            analyzer.record_transition(RrcNasState::DlCcch, RrcNasState::UlDcch);
        }

        let event = analyzer
            .record_transition(RrcNasState::DlCcch, RrcNasState::Nas)
            .expect("a sufficiently surprising new edge should be reported");
        assert_eq!(event.event_type, EventType::Medium);
        assert!(event.message.contains("surprisal="));
        assert!(analyzer
            .record_transition(RrcNasState::DlCcch, RrcNasState::Nas)
            .is_none());
    }

    #[test]
    fn analyzer_is_disabled_by_default() {
        assert!(!MarkovRrcEntropyAnalyzer::metadata().default_enabled);
    }
}
