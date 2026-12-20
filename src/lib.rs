use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui, widgets, EguiState};
use std::num::NonZeroU32;
use std::sync::Arc;

struct SawSynth {
    params: Arc<SawParams>,
    sample_rate: f32,
    phase: f32,
    note: Option<u8>,
    velocity: f32,
}

#[derive(Params)]
struct SawParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,

    #[id = "gain"]
    gain: FloatParam,
}

impl Default for SawSynth {
    fn default() -> Self {
        Self {
            params: Arc::new(SawParams::default()),
            sample_rate: 48000.0,
            phase: 0.0,
            note: None,
            velocity: 0.0,
        }
    }
}

impl Default for SawParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(300, 140),

            gain: FloatParam::new(
                "Volume",
                util::db_to_gain(-12.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-60.0),
                    max: util::db_to_gain(0.0),
                    factor: FloatRange::gain_skew_factor(-60.0, 0.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(2))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
        }
    }
}

impl Plugin for SawSynth {
    const NAME: &'static str = "Saw Synth";
    const VENDOR: &'static str = "Tuo Nome";
    const URL: &'static str = "https://example.com";
    const EMAIL: &'static str = "info@example.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Nessun input audio, uscita stereo
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    // Input MIDI
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            (),
            |_, _| {},
            move |egui_ctx, setter, _state| {
                egui::CentralPanel::default().show(egui_ctx, |ui| {
                    ui.heading("Saw Synth");
                    ui.add_space(10.0);
                    ui.label("Volume");
                    ui.add(widgets::ParamSlider::for_param(&params.gain, setter));
                });
            },
        )
    }

    fn initialize(
        &mut self,
        _layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        // La sample rate la sceglie la DAW (es. 48000 Hz)
        self.sample_rate = buffer_config.sample_rate;
        true
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.note = None;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let mut next_event = context.next_event();

        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            // Gestione MIDI con precisione al campione
            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }
                match event {
                    NoteEvent::NoteOn { note, velocity, .. } => {
                        self.note = Some(note);
                        self.velocity = velocity;
                    }
                    NoteEvent::NoteOff { note, .. } => {
                        if self.note == Some(note) {
                            self.note = None;
                        }
                    }
                    _ => (),
                }
                next_event = context.next_event();
            }

            let gain = self.params.gain.smoothed.next();
            let mut sample = 0.0;

            if let Some(n) = self.note {
                let freq = util::midi_note_to_freq(n);

                // Saw: la fase va da 0 a 1, la trasformo in -1..1
                sample = (self.phase * 2.0 - 1.0) * self.velocity * gain;

                self.phase += freq / self.sample_rate;
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                }
            }

            // Stesso segnale su sinistro e destro
            for s in channel_samples {
                *s = sample;
            }
        }

        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for SawSynth {
    const VST3_CLASS_ID: [u8; 16] = *b"SawSynthTuoNome1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_vst3!(SawSynth);
