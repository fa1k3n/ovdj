#pragma once
// Puckspin's own sound (#90): a Rust library (src/lib.rs). Every text is UTF-8; one that is returned is freed with
// ps_text_free. No call waits for the network or for a sound card, except ps_outputs, which asks the sound server.
#ifdef __cplusplus
extern "C" {
#endif
typedef struct PsListen PsListen;

/// The outputs of this computer: [{"id":"…","name":"…"}].
char *ps_outputs(void);
/// Listens to the server at `host`:`port`, with the token of the pairing ("" on its own machine), on `output` ("" : the
/// system's default). It connects again by itself. End it with ps_listen_stop.
PsListen *ps_listen(const char *host, unsigned short port, const char *token, const char *output);
/// {"state":"connecting"|"on"|"refused","error":"…","level":0.0–1.0 (the last tenth of a second's peak),"waits":ms in the buffer}
char *ps_listen_status(const PsListen *l);
void ps_listen_stop(PsListen *l);
void ps_text_free(char *text);
#ifdef __cplusplus
}
#endif
