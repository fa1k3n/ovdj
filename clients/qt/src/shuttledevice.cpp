#include "shuttledevice.h"

#include "hid.h"

#include <QMetaObject>
#include <algorithm>

namespace {
constexpr unsigned short Vendor = 0x0b33, Product = 0x0030;
constexpr int LookMs = 2000, PollMs = 50;
} // namespace

ShuttleState::Change ShuttleState::take(const QByteArray &r) {
    Change c;
    c.shuttle = m_shuttle;
    if (r.size() < ReportLen)
        return c;
    const auto byte = [&](int i) { return int(uchar(r[i])); };
    // what no ring can say is held to its ends
    c.shuttle = m_shuttle = std::clamp(int(qint8(r[0])), -Most, Most);
    const int jog = byte(1);
    if (m_jog >= 0)
        c.jog = qint8(jog - m_jog); // the short way round
    m_jog = jog;
    const unsigned now = (byte(3) | byte(4) << 8) & ((1u << Buttons) - 1);
    for (int b = 0; b < Buttons; ++b)
        if ((now ^ m_buttons) >> b & 1)
            (now >> b & 1 ? c.down : c.up) << b + 1;
    m_buttons = now;
    return c;
}

ShuttleDevice *ShuttleDevice::make(const QString &serial) {
    if (!FakeBus::fakes("shuttle"))
        return new HidShuttle(serial);
    auto *fake = new FakeShuttle;
    fake->follow(serial);
    return fake;
}

void FakeShuttle::follow(const QString &serial) {
    const auto is = [this, serial] {
        if (const bool on = !FakeBus::bus().at("shuttle", serial).kind.isEmpty(); on != m_on)
            plug(on);
    };
    is();
    connect(&FakeBus::bus(), &FakeBus::changed, this, is);
}

QList<Plugged> HidShuttle::found(QString &) {
    if (!Hid::begin())
        return {}; // HidDeck says so, for both
    QList<Plugged> all;
    {
        QMutexLocker shared(&Hid::lock());
        for (const Hid::Unit &u : Hid::units("shuttle", Vendor, Product))
            all << Plugged{"shuttle", u.serial, "ShuttlePRO v2", {}};
    }
    Hid::end();
    return all;
}

HidShuttle::HidShuttle(const QString &serial, QObject *parent) : ShuttleDevice(parent), m_serial(serial) {
    m_thread = QThread::create([this] { run(); });
    m_thread->setObjectName("shuttle");
    m_thread->start();
}

HidShuttle::~HidShuttle() {
    m_stop = true;
    m_thread->wait();
    delete m_thread;
}

QString HidShuttle::problem() const {
    QMutexLocker l(&m_lock);
    return m_problem;
}

void HidShuttle::tell(bool on, const QString &problem) {
    {
        QMutexLocker l(&m_lock);
        if (m_connected == on && m_problem == problem)
            return;
        m_connected = on;
        m_problem = problem;
    }
    QMetaObject::invokeMethod(this, [this] { emit connectedChanged(); }, Qt::QueuedConnection);
}

void HidShuttle::run() {
    if (!Hid::begin()) {
        qWarning("ShuttlePRO: cannot use USB HID");
        return tell(false, tr("Cannot use USB HID on this computer"));
    }
    hid_device *dev = nullptr;
    QByteArray path;
    while (!m_stop) {
        if (!dev) {
            bool there = false;
            {
                QMutexLocker shared(&Hid::lock());
                for (const Hid::Unit &u : Hid::units("shuttle", Vendor, Product))
                    if (u.serial == m_serial) {
                        there = true;
                        path = u.path;
                        dev = hid_open_path(path.constData());
                        break;
                    }
                if (dev)
                    Devices::hold("shuttle", path, m_serial);
            }
            if (dev)
                qInfo("ShuttlePRO connected");
#ifdef Q_OS_WIN
            tell(dev, there && !dev ? tr("A ShuttlePRO is plugged in but cannot be opened. Close other programs that use it.") : QString());
#else
            // usually permissions: the udev rule (60-ovdj-shuttlepro.rules) is missing
            tell(dev, there && !dev ? tr("A ShuttlePRO is plugged in but cannot be opened (is the udev rule installed?)") : QString());
#endif
            if (!dev) {
                for (int waited = 0; waited < LookMs && !m_stop; waited += 100)
                    QThread::msleep(100);
                continue;
            }
        }
        unsigned char in[64] = {};
        const int n = hid_read_timeout(dev, in, sizeof in, PollMs);
        if (n < 0) {
            qInfo("ShuttlePRO gone");
            hid_close(dev);
            dev = nullptr;
            Devices::release("shuttle", path);
            tell(false, {});
        } else if (n > 0) {
            const QByteArray r(reinterpret_cast<const char *>(in), n);
            QMetaObject::invokeMethod(this, [this, r] { emit report(r); }, Qt::QueuedConnection);
        }
    }
    if (dev) {
        hid_close(dev);
        Devices::release("shuttle", path);
    }
    Hid::end();
}
