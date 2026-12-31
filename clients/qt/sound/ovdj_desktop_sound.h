#pragma once
// OV DJ Desktop's own sound (#90): a Rust library (src/lib.rs). Every text is UTF-8; one that is returned is freed with
// ps_text_free. No call waits for the network or for a sound card, except ps_outputs, which asks the sound server.
#ifdef __cplusplus
extern "C" {
#endif
typedef struct PsListen PsListen;

/// The outputs of this computer: [{"id":"…","name":"…"}].
char *ps_outputs(void);
/// Listens to the server at `host`:`port`, with the token of the pairing ("" on its own machine), on `output` ("" : the
/// system's default). It connects again by itself. End it with ps_listen_stop.
/// `key`, a box's (OvcpClient::key): the connection is encrypted, and only with that key. Empty: in plain text.
PsListen *ps_listen(const char *host, unsigned short port, const char *token, const char *key, const char *output);
/// {"state":"connecting"|"on"|"refused","error":"…","level":0.0–1.0 (the last tenth of a second's peak),"waits":ms in the buffer}
char *ps_listen_status(const PsListen *l);
void ps_listen_stop(PsListen *l);

/// This computer's microphones: [{"id":"…","name":"…"}].
char *ps_inputs(void);
typedef struct PsVoice PsVoice;
/// Ready to talk to the arena (#158) from the microphone `input` ("" : the system's default); `name` is this desk's, for a
/// server on this machine. The microphone is opened only while ps_voice_hold or ps_voice_try says so.
PsVoice *ps_voice(const char *host, unsigned short port, const char *token, const char *key, const char *name, const char *input);
/// How much the microphone is raised, and the level below which nothing is sent, dB.
void ps_voice_set(const PsVoice *v, float gain, float gate);
/// Talk while `down`: the music goes to `duck` (0 to 1), the voice to `channel` (0: the first).
void ps_voice_hold(const PsVoice *v, bool down, double duck, unsigned channel);
/// Only the level, nothing is sent.
void ps_voice_try(const PsVoice *v, bool on);
/// {"state":"connecting"|"ready"|"talking"|"busy"|"failed"|"refused","by":"who talks","error":"…","level":dB,"open":the gate,
///  "delay":ms or null,"parts":[this computer, the network, the server with its sound card] of it, ms}
char *ps_voice_status(const PsVoice *v);
void ps_voice_stop(PsVoice *v);

typedef struct PsPlayer PsPlayer;
/// Plays a file of this computer's once on `output` ("": the system's default), beside everything else (#404).
PsPlayer *ps_play(const char *file, const char *output);
/// Fades it out in a moment; its status says when it is over.
void ps_play_fade(const PsPlayer *p);
/// {"over":true when it is at its end, stopped, or failed,"played":seconds,"error":"…"}
char *ps_play_status(const PsPlayer *p);
/// Silence at once, and gone.
void ps_play_end(PsPlayer *p);

void ps_text_free(char *text);
#ifdef __cplusplus
}
#endif
