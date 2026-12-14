use serde::{Deserialize, Serialize};

pub const CENTER_HZ: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub enum EqualizerPreset {
    #[default]
    Flat,
    Bass,
    Vocal,
    Treble,
}

impl EqualizerPreset {
    pub const ALL: [Self; 4] = [Self::Flat, Self::Bass, Self::Vocal, Self::Treble];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::Bass => "Bass",
            Self::Vocal => "Vocal",
            Self::Treble => "Treble",
        }
    }

    pub fn gains(self) -> [f32; 10] {
        match self {
            Self::Flat => [0.0; 10],
            Self::Bass => [5.0, 4.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Self::Vocal => [-2.0, -1.0, 0.0, 1.0, 2.0, 2.0, 1.0, 0.0, -1.0, -2.0],
            Self::Treble => [-2.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum DolbyAtmosMode {
    #[default]
    Dynamic,
    MusicBalanced,
    MusicWarm,
    MusicDetailed,
    Movie,
    Game,
    Voice,
}

impl DolbyAtmosMode {
    pub const ALL: [Self; 7] = [
        Self::Dynamic,
        Self::MusicBalanced,
        Self::MusicWarm,
        Self::MusicDetailed,
        Self::Movie,
        Self::Game,
        Self::Voice,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dynamic => "Dynamic",
            Self::MusicBalanced => "Music (Balanced)",
            Self::MusicWarm => "Music (Warm)",
            Self::MusicDetailed => "Music (Detailed)",
            Self::Movie => "Movie",
            Self::Game => "Game",
            Self::Voice => "Voice",
        }
    }
}
