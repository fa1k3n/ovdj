#include "mididevice.h"

#include <QMutex>
#include <QMutexLocker>
#include <QThread>
#include <QTimer>
#include <atomic>
#include <utility>

MidiDevice *MidiDevice::make() {
    if (qEnvironmentVariable("PUCKSPIN_MIDI_DEVICE") == "fake")
        return new FakeMidi;
    return new SystemMidi;
}

#ifdef Q_OS_WIN

#include <windows.h>
#include <mmsystem.h>

struct SystemMidi::Private {
    SystemMidi *q;
    HMIDIIN in = nullptr;
    HMIDIOUT out = nullptr;
    QString name, problem;
    QTimer look{}; // its constructor is explicit: without the braces Private{this} does not compile

    static void CALLBACK heard(HMIDIIN, UINT what, DWORD_PTR self, DWORD_PTR m, DWORD_PTR) {
        if (what != MIM_DATA)
            return;
        const int status = int(m & 0xff), a = int(m >> 8 & 0x7f), b = int(m >> 16 & 0x7f);
        if (status < 0xf0) // on winmm's own thread: the signal is queued to the owner's
            QMetaObject::invokeMethod(reinterpret_cast<SystemMidi *>(self), [q = reinterpret_cast<SystemMidi *>(self), status, a, b] { emit q->message(status, a, b); }, Qt::QueuedConnection);
    }
    void close() {
        if (in) {
            midiInStop(in);
            midiInReset(in);
            midiInClose(in);
        }
        if (out)
            midiOutClose(out);
        in = nullptr;
        out = nullptr;
        name.clear();
    }
    void find() {
        const UINT n = midiInGetNumDevs();
        MIDIINCAPSW c;
        if (in) {
            for (UINT i = 0; i < n; ++i)
                if (midiInGetDevCapsW(i, &c, sizeof c) == MMSYSERR_NOERROR && QString::fromWCharArray(c.szPname) == name)
                    return;
            close();
            emit q->connectedChanged();
            return;
        }
        const QString before = std::exchange(problem, {});
        for (UINT i = 0; i < n && !in; ++i) {
            if (midiInGetDevCapsW(i, &c, sizeof c) != MMSYSERR_NOERROR)
                continue;
            const QString is = QString::fromWCharArray(c.szPname);
            if (midiInOpen(&in, i, DWORD_PTR(&heard), DWORD_PTR(q), CALLBACK_FUNCTION) != MMSYSERR_NOERROR) {
                in = nullptr;
                problem = SystemMidi::tr("%1 is used by another program").arg(is);
                continue;
            }
            name = is;
            problem.clear();
            MIDIOUTCAPSW o;
            for (UINT k = 0; k < midiOutGetNumDevs() && !out; ++k)
                if (midiOutGetDevCapsW(k, &o, sizeof o) == MMSYSERR_NOERROR && QString::fromWCharArray(o.szPname) == name
                    && midiOutOpen(&out, k, 0, 0, CALLBACK_NULL) != MMSYSERR_NOERROR)
                    out = nullptr;
            midiInStart(in);
        }
        if (in || problem != before)
            emit q->connectedChanged();
    }
};

SystemMidi::SystemMidi(QObject *parent) : MidiDevice(parent), d(new Private{this}) {
    connect(&d->look, &QTimer::timeout, this, [this] { d->find(); });
    d->look.start(2000);
    QTimer::singleShot(0, this, [this] { d->find(); });
}
SystemMidi::~SystemMidi() { d->close(); }
bool SystemMidi::connected() const { return d->in; }
QString SystemMidi::name() const { return d->name; }
QString SystemMidi::problem() const { return d->problem; }
void SystemMidi::send(int status, int a, int b) {
    if (d->out)
        midiOutShortMsg(d->out, DWORD(status | a << 8 | b << 16));
}

#else

#include <alsa/asoundlib.h>
#include <fcntl.h>
#include <poll.h>
#include <unistd.h>

struct SystemMidi::Private {
    SystemMidi *q;
    QThread *thread = nullptr;
    std::atomic<bool> stop{false};
    int wake[2] = {-1, -1};
    mutable QMutex lock;
    // guarded by lock
    QString name, problem;
    QList<QList<int>> out;

    // on the thread only
    snd_seq_t *seq = nullptr;
    int port = -1, client = -1, clientPort = -1;

    void say(const QString &n, const QString &p) {
        {
            QMutexLocker l(&lock);
            if (n == name && p == problem)
                return;
            name = n;
            problem = p;
            if (n.isEmpty())
                out.clear();
        }
        QMetaObject::invokeMethod(q, [q = q] { emit q->connectedChanged(); }, Qt::QueuedConnection);
    }
    bool open() {
        if (const int e = snd_seq_open(&seq, "default", SND_SEQ_OPEN_DUPLEX, SND_SEQ_NONBLOCK); e < 0) {
            seq = nullptr;
            say({}, SystemMidi::tr("MIDI cannot be used on this computer: %1").arg(QString::fromLocal8Bit(snd_strerror(e))));
            return false;
        }
        snd_seq_set_client_name(seq, "OV DJ");
        port = snd_seq_create_simple_port(seq, "controller", SND_SEQ_PORT_CAP_READ | SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE, SND_SEQ_PORT_TYPE_APPLICATION);
        // what comes and goes is told by the system's own port
        snd_seq_connect_from(seq, port, SND_SEQ_CLIENT_SYSTEM, SND_SEQ_PORT_SYSTEM_ANNOUNCE);
        say({}, {});
        return port >= 0;
    }
    /// The first port of a sound card that can be listened to. Programs' own ports are none, nor is "Midi Through".
    void find() {
        snd_seq_client_info_t *c;
        snd_seq_port_info_t *p;
        snd_seq_client_info_alloca(&c);
        snd_seq_port_info_alloca(&p);
        snd_seq_client_info_set_client(c, -1);
        constexpr unsigned Reads = SND_SEQ_PORT_CAP_READ | SND_SEQ_PORT_CAP_SUBS_READ, Writes = SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE;
        while (client < 0 && snd_seq_query_next_client(seq, c) >= 0) {
            if (snd_seq_client_info_get_type(c) != SND_SEQ_KERNEL_CLIENT || snd_seq_client_info_get_card(c) < 0)
                continue;
            snd_seq_port_info_set_client(p, snd_seq_client_info_get_client(c));
            snd_seq_port_info_set_port(p, -1);
            while (client < 0 && snd_seq_query_next_port(seq, p) >= 0) {
                const unsigned can = snd_seq_port_info_get_capability(p);
                const int at = snd_seq_port_info_get_client(p), on = snd_seq_port_info_get_port(p);
                if ((can & Reads) != Reads || snd_seq_connect_from(seq, port, at, on) < 0)
                    continue;
                if ((can & Writes) == Writes)
                    snd_seq_connect_to(seq, port, at, on);
                client = at;
                clientPort = on;
                say(QString::fromUtf8(snd_seq_client_info_get_name(c)), {});
            }
        }
    }
    void heard(int status, int a, int b) {
        QMetaObject::invokeMethod(q, [q = q, status, a, b] { emit q->message(status, a, b); }, Qt::QueuedConnection);
    }
    void take(const snd_seq_event_t *e) {
        const auto &n = e->data.note;
        const auto &c = e->data.control;
        switch (e->type) {
        case SND_SEQ_EVENT_NOTEON: return heard(0x90 | n.channel, n.note, n.velocity);
        case SND_SEQ_EVENT_NOTEOFF: return heard(0x80 | n.channel, n.note, 0);
        case SND_SEQ_EVENT_CONTROLLER: return heard(0xb0 | c.channel, int(c.param), c.value);
        case SND_SEQ_EVENT_PITCHBEND: return heard(0xe0 | c.channel, (c.value + 8192) & 0x7f, (c.value + 8192) >> 7);
        case SND_SEQ_EVENT_CLIENT_EXIT:
        case SND_SEQ_EVENT_PORT_EXIT:
            if (e->data.addr.client == client && (e->type == SND_SEQ_EVENT_CLIENT_EXIT || e->data.addr.port == clientPort)) {
                client = -1;
                say({}, {});
            }
            return;
        default: return;
        }
    }
    void write() {
        QList<QList<int>> all;
        {
            QMutexLocker l(&lock);
            all.swap(out);
        }
        for (const QList<int> &m : all) {
            snd_seq_event_t e;
            snd_seq_ev_clear(&e);
            snd_seq_ev_set_source(&e, port);
            snd_seq_ev_set_subs(&e);
            snd_seq_ev_set_direct(&e);
            if ((m[0] & 0xf0) == 0x90)
                snd_seq_ev_set_noteon(&e, m[0] & 0xf, m[1], m[2]);
            else
                snd_seq_ev_set_controller(&e, m[0] & 0xf, m[1], m[2]);
            snd_seq_event_output_direct(seq, &e);
        }
    }
    void run() {
        while (!stop) {
            if (!seq && !open()) {
                pollfd w{wake[0], POLLIN, 0};
                poll(&w, 1, 2000);
                continue;
            }
            if (client < 0)
                find();
            const int n = snd_seq_poll_descriptors_count(seq, POLLIN);
            QList<pollfd> fds(n + 1);
            snd_seq_poll_descriptors(seq, fds.data(), unsigned(n), POLLIN);
            fds[n] = {wake[0], POLLIN, 0};
            poll(fds.data(), nfds_t(fds.size()), 2000);
            char gone[64];
            while (::read(wake[0], gone, sizeof gone) > 0) {
            }
            snd_seq_event_t *e = nullptr;
            // -ENOSPC: some were lost, the next ones are good
            for (int r; (r = snd_seq_event_input(seq, &e)) >= 0 || r == -ENOSPC;)
                if (r >= 0 && e)
                    take(e);
            if (client >= 0)
                write();
        }
        if (seq)
            snd_seq_close(seq);
    }
    void poke() {
        const char c = 1;
        [[maybe_unused]] const auto r = ::write(wake[1], &c, 1);
    }
};

SystemMidi::SystemMidi(QObject *parent) : MidiDevice(parent), d(new Private{this}) {
    if (pipe2(d->wake, O_NONBLOCK | O_CLOEXEC) != 0) {
        d->problem = tr("MIDI cannot be used on this computer: %1").arg(QString::fromLocal8Bit(strerror(errno)));
        return;
    }
    d->thread = QThread::create([p = d.get()] { p->run(); });
    d->thread->start();
}
SystemMidi::~SystemMidi() {
    d->stop = true;
    if (d->thread) {
        d->poke();
        d->thread->wait();
        delete d->thread;
        ::close(d->wake[0]);
        ::close(d->wake[1]);
    }
}
bool SystemMidi::connected() const { return !name().isEmpty(); }
QString SystemMidi::name() const {
    QMutexLocker l(&d->lock);
    return d->name;
}
QString SystemMidi::problem() const {
    QMutexLocker l(&d->lock);
    return d->problem;
}
void SystemMidi::send(int status, int a, int b) {
    {
        QMutexLocker l(&d->lock);
        if (d->name.isEmpty())
            return;
        d->out << QList<int>{status, a, b};
    }
    d->poke();
}

#endif
