#include "mididevice.h"

#include <QFile>
#include <QFileInfo>
#include <QMutex>
#include <QMutexLocker>
#include <QThread>
#include <QTimer>
#include <atomic>
#include <utility>

MidiDevice *MidiDevice::make(const QString &serial) {
    if (!FakeBus::fakes("midi"))
        return new SystemMidi(serial);
    auto *fake = new FakeMidi;
    fake->follow(serial);
    return fake;
}

void FakeMidi::follow(const QString &serial) {
    const auto is = [this, serial] {
        const Plugged p = FakeBus::bus().at("midi", serial);
        if (!p.kind.isEmpty())
            m_name = p.name;
        if (const bool on = !p.kind.isEmpty(); on != m_on)
            plug(on);
    };
    is();
    connect(&FakeBus::bus(), &FakeBus::changed, this, is);
}

namespace {
/// A controller as the system lists it. `serial`: Plugged::serial, its name and its serial number.
struct Port {
    QString place, name, serial;
    int client = -1, port = -1; // on Windows: the numbers of its input and its output
    bool writes = false;
};
QList<Port> known(QList<Port> all) {
    QList<Devices::Unit> ids;
    for (int i = 0; i < all.size(); ++i)
        ids << Devices::Unit{all[i].place, all[i].serial, i};
    for (const Devices::Unit &u : Devices::numbered("midi", ids))
        all[u.at].serial = u.serial;
    return all;
}
QList<Plugged> plugged(const QList<Port> &ports) {
    QList<Plugged> all;
    for (const Port &p : ports)
        all << Plugged{"midi", p.serial, p.name, {}};
    return all;
}
} // namespace

#ifdef Q_OS_WIN

#include <windows.h>
#include <mmsystem.h>

namespace {
/// Where the input is, by the name of its device: its number changes when another one comes or goes.
QString placeOf(UINT i) {
    constexpr UINT Query = 0x0800 + 12, QuerySize = 0x0800 + 13; // DRV_QUERYDEVICEINTERFACE and …SIZE, of mmddk.h
    const auto dev = reinterpret_cast<HMIDIIN>(UINT_PTR(i));
    ULONG bytes = 0;
    if (midiInMessage(dev, QuerySize, DWORD_PTR(&bytes), 0) == MMSYSERR_NOERROR && bytes >= sizeof(wchar_t)) {
        QList<wchar_t> name(bytes / sizeof(wchar_t) + 1, L'\0');
        if (midiInMessage(dev, Query, DWORD_PTR(name.data()), bytes) == MMSYSERR_NOERROR)
            return QString::fromWCharArray(name.constData());
    }
    return QString::number(i);
}
QList<Port> ports() {
    QList<Port> all;
    MIDIINCAPSW c;
    for (UINT i = 0; i < midiInGetNumDevs(); ++i) {
        if (midiInGetDevCapsW(i, &c, sizeof c) != MMSYSERR_NOERROR)
            continue;
        Port p;
        p.name = QString::fromWCharArray(c.szPname);
        p.serial = p.name + "/"; // Windows does not tell its serial number
        p.place = placeOf(i);
        p.client = int(i);
        // its output is the one with the same name; of two alike the first belongs to the first
        int nth = 0;
        for (const Port &o : std::as_const(all))
            nth += o.name == p.name;
        MIDIOUTCAPSW o;
        for (UINT k = 0; k < midiOutGetNumDevs() && p.port < 0; ++k)
            if (midiOutGetDevCapsW(k, &o, sizeof o) == MMSYSERR_NOERROR && QString::fromWCharArray(o.szPname) == p.name && nth-- == 0)
                p.port = int(k);
        all << p;
    }
    return known(all);
}
} // namespace

struct SystemMidi::Private {
    SystemMidi *q;
    QString serial;
    HMIDIIN in = nullptr;
    HMIDIOUT out = nullptr;
    QString name{}, problem{}, place{};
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
        if (in)
            Devices::release("midi", place);
        in = nullptr;
        out = nullptr;
        name.clear();
    }
    void find() {
        const QList<Port> all = ports();
        if (in) {
            for (const Port &p : all)
                if (p.serial == serial)
                    return;
            close();
            emit q->connectedChanged();
            return;
        }
        const QString before = std::exchange(problem, {});
        for (const Port &p : all) {
            if (p.serial != serial)
                continue;
            if (midiInOpen(&in, UINT(p.client), DWORD_PTR(&heard), DWORD_PTR(q), CALLBACK_FUNCTION) != MMSYSERR_NOERROR) {
                in = nullptr;
                problem = SystemMidi::tr("%1 is used by another program").arg(p.name);
                break;
            }
            name = p.name;
            place = p.place;
            Devices::hold("midi", place, serial);
            if (p.port >= 0 && midiOutOpen(&out, UINT(p.port), 0, 0, CALLBACK_NULL) != MMSYSERR_NOERROR)
                out = nullptr;
            midiInStart(in);
            break;
        }
        if (in || problem != before)
            emit q->connectedChanged();
    }
};

QList<Plugged> SystemMidi::found(QString &) { return plugged(ports()); }
SystemMidi::SystemMidi(const QString &serial, QObject *parent) : MidiDevice(parent), d(new Private{this, serial}) {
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

namespace {
/// The USB serial number of a sound card, "" for none.
QString serialOf(int card) {
    // the card's device is one of the USB device's interfaces: the number is a folder up
    const QString at = QFileInfo(QString("/sys/class/sound/card%1/device").arg(card)).canonicalFilePath();
    QFile f(at + "/../serial");
    return !at.isEmpty() && f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()).trimmed() : QString();
}
/// The sound cards' ports that can be listened to, the first of each card. Programs' own ports are none, nor is "Midi Through".
QList<Port> ports(snd_seq_t *seq) {
    QList<Port> all;
    snd_seq_client_info_t *c;
    snd_seq_port_info_t *p;
    snd_seq_client_info_alloca(&c);
    snd_seq_port_info_alloca(&p);
    snd_seq_client_info_set_client(c, -1);
    constexpr unsigned Reads = SND_SEQ_PORT_CAP_READ | SND_SEQ_PORT_CAP_SUBS_READ, Writes = SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE;
    while (snd_seq_query_next_client(seq, c) >= 0) {
        const int card = snd_seq_client_info_get_card(c);
        if (snd_seq_client_info_get_type(c) != SND_SEQ_KERNEL_CLIENT || card < 0)
            continue;
        snd_seq_port_info_set_client(p, snd_seq_client_info_get_client(c));
        snd_seq_port_info_set_port(p, -1);
        while (snd_seq_query_next_port(seq, p) >= 0) {
            const unsigned can = snd_seq_port_info_get_capability(p);
            if ((can & Reads) != Reads)
                continue;
            const QString name = QString::fromUtf8(snd_seq_client_info_get_name(c));
            const int client = snd_seq_port_info_get_client(p);
            all << Port{QString("%1").arg(client, 4, 10, QChar('0')), name, name + "/" + serialOf(card), client, snd_seq_port_info_get_port(p), (can & Writes) == Writes};
            break;
        }
    }
    return known(all);
}
} // namespace

struct SystemMidi::Private {
    SystemMidi *q;
    QString serial;
    QThread *thread = nullptr;
    std::atomic<bool> stop{false};
    int wake[2] = {-1, -1};
    mutable QMutex lock;
    // guarded by lock
    QString name{}, problem{};
    QList<QList<int>> out{};

    // on the thread only
    snd_seq_t *seq = nullptr;
    int port = -1, client = -1, clientPort = -1;
    QString place{};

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
    void find() {
        for (const Port &p : ports(seq))
            if (p.serial == serial && snd_seq_connect_from(seq, port, p.client, p.port) >= 0) {
                if (p.writes)
                    snd_seq_connect_to(seq, port, p.client, p.port);
                client = p.client;
                clientPort = p.port;
                place = p.place;
                Devices::hold("midi", place, serial);
                return say(p.name, {});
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
                Devices::release("midi", place);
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
            else if ((m[0] & 0xf0) == 0xe0)
                snd_seq_ev_set_pitchbend(&e, m[0] & 0xf, (m[2] << 7 | m[1]) - 8192);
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
        if (client >= 0)
            Devices::release("midi", place);
        if (seq)
            snd_seq_close(seq);
    }
    void poke() {
        const char c = 1;
        [[maybe_unused]] const auto r = ::write(wake[1], &c, 1);
    }
};

QList<Plugged> SystemMidi::found(QString &problem) {
    snd_seq_t *seq = nullptr;
    if (const int e = snd_seq_open(&seq, "default", SND_SEQ_OPEN_DUPLEX, SND_SEQ_NONBLOCK); e < 0) {
        problem = tr("MIDI cannot be used on this computer: %1").arg(QString::fromLocal8Bit(snd_strerror(e)));
        return {};
    }
    const QList<Plugged> all = plugged(ports(seq));
    snd_seq_close(seq);
    return all;
}

SystemMidi::SystemMidi(const QString &serial, QObject *parent) : MidiDevice(parent), d(new Private{this, serial}) {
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
