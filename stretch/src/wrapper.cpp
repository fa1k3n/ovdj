// Signalsmith Stretch for Rust: whole frames in and out, the channels side by side as a sound card has them.
#include "signalsmith-stretch.h"

namespace {
struct Side {
	float *data;
	int step;
	float &operator[](int i) const { return data[(size_t)i * step]; }
};
struct Frames {
	float *data;
	int channels;
	Side operator[](int c) const { return {data + c, channels}; }
};
struct Stretch {
	// always the same seed: the same song sounds the same each time
	signalsmith::stretch::SignalsmithStretch<float> it{1};
	int channels;
};
}

extern "C" {
void *ovdj_stretch_new(int channels, float rate) {
	auto *s = new Stretch;
	s->channels = channels;
	// the work is spread evenly over the calls: no single one is long
	s->it.presetDefault(channels, rate, true);
	return s;
}
void ovdj_stretch_free(void *s) { delete static_cast<Stretch *>(s); }
int ovdj_stretch_in(const void *s) { return static_cast<const Stretch *>(s)->it.inputLatency(); }
int ovdj_stretch_out(const void *s) { return static_cast<const Stretch *>(s)->it.outputLatency(); }
int ovdj_stretch_block(const void *s) {
	auto &it = static_cast<const Stretch *>(s)->it;
	return it.blockSamples() + it.intervalSamples();
}
void ovdj_stretch_seek(void *s, const float *in, int frames, double speed) {
	auto *x = static_cast<Stretch *>(s);
	x->it.seek(Frames{const_cast<float *>(in), x->channels}, frames, speed);
}
void ovdj_stretch_process(void *s, const float *in, int frames, float *out, int wanted) {
	auto *x = static_cast<Stretch *>(s);
	x->it.process(Frames{const_cast<float *>(in), x->channels}, frames, Frames{out, x->channels}, wanted);
}
}
