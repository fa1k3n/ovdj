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

ShuttleDevice *ShuttleDevice::make() {
    if (qEnvironmentVariable("OVDJ_SHUTTLE_DEVICE") == "fake")
        return new FakeShuttle;
    return new HidShuttle;
}

HidShuttle::HidShuttle(QObject *parent) : ShuttleDevice(parent) {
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
    while (!m_stop) {
        if (!dev) {
            bool there = false;
            {
                QMutexLocker shared(&Hid::lock());
                hid_device_info *all = hid_enumerate(Vendor, Product);
                there = all;
                dev = all ? hid_open_path(all->path) : nullptr;
                hid_free_enumeration(all);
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
            tell(false, {});
        } else if (n > 0) {
            const QByteArray r(reinterpret_cast<const char *>(in), n);
            QMetaObject::invokeMethod(this, [this, r] { emit report(r); }, Qt::QueuedConnection);
        }
    }
    if (dev)
        hid_close(dev);
    Hid::end();
}
