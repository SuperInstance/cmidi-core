//! Agent identity: roles, instruments, and channels.
//!
//! In CMIDI, each conversation participant is an **agent** identified by a
//! MIDI channel (0–15). An agent's role determines their General MIDI
//! instrument patch, shaping how they "sound" in the encoded discourse.
//!
//! | Role       | Program # | Instrument        | Personality          |
//! |-----------|-----------|-------------------|----------------------|
//! | Researcher| 68        | Oboe              | Inquisitive, piercing|
//! | Builder   | 42        | Cello             | Foundational, harmonic|
//! | Critic    | 56        | Trumpet           | Sharp, cutting       |
//! | Integrator| 0         | Piano             | Connecting, voicing  |
//! | Explorer  | 65        | Alto Sax          | Improvisational      |
//! | Conductor | 48        | String Ensemble   | Holds it together    |
//! | Guardian  | 47        | Timpani           | Sentinel, boundary   |
//! | Narrator  | 52        | Choir             | Storytelling         |

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// AgentRole — personality mapped to GM instrument
// ═══════════════════════════════════════════════════════════════════════

/// Agent personality / role mapped to a General MIDI instrument patch.
///
/// The discriminant is the GM program number (0–127).
///
/// # Example
///
/// ```
/// use cmidi_core::AgentRole;
///
/// assert_eq!(AgentRole::Researcher.program_number(), 68); // Oboe
/// assert_eq!(AgentRole::Critic.program_number(), 56);     // Trumpet
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AgentRole {
    /// Oboe — inquisitive, piercing.
    Researcher = 68,
    /// Cello — foundational, harmonic.
    Builder = 42,
    /// Trumpet — sharp, cutting.
    Critic = 56,
    /// Piano — connecting, voicing all parts.
    Integrator = 0,
    /// Alto Sax — improvisational, wandering.
    Explorer = 65,
    /// String Ensemble — holds everything together.
    Conductor = 48,
    /// Timpani — sentinel, boundary enforcer.
    Guardian = 47,
    /// Choir — storytelling voice.
    Narrator = 52,
}

impl AgentRole {
    /// Returns the General MIDI program number for this role.
    pub fn program_number(&self) -> u8 {
        *self as u8
    }
}

// ═══════════════════════════════════════════════════════════════════════
// CMAgent — a participant in a CMIDI conversation
// ═══════════════════════════════════════════════════════════════════════

/// An agent participating in a CMIDI conversation.
///
/// Each agent occupies one MIDI channel (0–15). Their role determines the
/// GM instrument patch and their confidence sets the default note velocity.
///
/// # Example
///
/// ```
/// use cmidi_core::{CMAgent, AgentRole};
///
/// let alice = CMAgent::new("alice", 0, AgentRole::Researcher);
/// assert_eq!(alice.instrument(), 68); // Oboe
/// assert_eq!(alice.channel, 0);
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CMAgent {
    /// Human-readable identifier (e.g. `"alice"`, `"gpt-4"`).
    pub id: String,
    /// MIDI channel (0–15). Must be unique within a conversation.
    pub channel: u8,
    /// Role determines the GM instrument patch.
    pub role: AgentRole,
    /// Default velocity for this agent's events (1–127).
    pub confidence: u8,
}

impl CMAgent {
    /// Create a new agent with default confidence (100).
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::{CMAgent, AgentRole};
    ///
    /// let agent = CMAgent::new("bob", 1, AgentRole::Critic);
    /// assert_eq!(agent.id, "bob");
    /// assert_eq!(agent.channel, 1);
    /// ```
    pub fn new(id: &str, channel: u8, role: AgentRole) -> Self {
        Self {
            id: id.into(),
            channel,
            role,
            confidence: 100,
        }
    }

    /// Returns the GM program number (instrument patch) for this agent's role.
    pub fn instrument(&self) -> u8 {
        self.role.program_number()
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_role_instruments() {
        assert_eq!(AgentRole::Researcher.program_number(), 68);
        assert_eq!(AgentRole::Builder.program_number(), 42);
        assert_eq!(AgentRole::Critic.program_number(), 56);
        assert_eq!(AgentRole::Integrator.program_number(), 0);
        assert_eq!(AgentRole::Explorer.program_number(), 65);
        assert_eq!(AgentRole::Conductor.program_number(), 48);
        assert_eq!(AgentRole::Guardian.program_number(), 47);
        assert_eq!(AgentRole::Narrator.program_number(), 52);
    }

    #[test]
    fn test_agent_new() {
        let agent = CMAgent::new("alice", 0, AgentRole::Researcher);
        assert_eq!(agent.id, "alice");
        assert_eq!(agent.channel, 0);
        assert_eq!(agent.confidence, 100);
        assert_eq!(agent.instrument(), 68);
    }
}
