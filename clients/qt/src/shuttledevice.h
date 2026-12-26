#pragma once
// A Contour ShuttlePRO v2 on USB (#384): an endless jog wheel with steps, a sprung shuttle ring around it with seven places
// each way, and 15 buttons. Found by its USB ids through hidapi, on a thread of its own, and found again after it was pulled
// out. It hands on the reports as they come; ShuttleState reads them. Behind ShuttleDevice, so that the tests and the
// automation port use one in memory.

#include "devices.h"

#include <QByteArray>
#include <QList>
#include <QMutex>
#include <QObject>
#include <QThread>
#include <atomic>

/// What the reports say, one after the other. A report is five bytes: the shuttle (-7 to 7, signed), the jog (a counter that
/// goes round at 256), one that is not used, and the buttons, a bit each, the lowest first.
class ShuttleState {
public:
    static constexpr int ReportLen = 5, Buttons = 15, Most = 7;
    struct Change {
        int shuttle = 0;
        /// Steps of the jog since the report before, clockwise above 0.
        int jog = 0;
        /// Buttons that went down and up, 1 to 15.
        QList<int> down, up;
    };
    /// What `report` changes. The first one only tells where the jog is. A report that is too short changes nothing.
    Change take(const QByteArray &report);
    /// Pulled out: nothing is known of the next one's jog.
    void forget() { *this = {}; }

private:
    int m_shuttle = 0, m_jog = -1;
    unsigned m_buttons = 0;
};

class ShuttleDevice : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    virtual bool connected() const = 0;
    /// Why it cannot be used, in words; empty when it can or none is plugged in.
    virtual QString problem() const { return {}; }

    /// The one with this serial number (Plugged::serial), or one in memory with OVDJ_SHUTTLE_DEVICE=fake (the Robot tests).
    static ShuttleDevice *make(const QString &serial);

signals:
    /// Delivered on the owner's thread.
    void connectedChanged();
    void report(const QByteArray &report);
};

/// One in memory: plugged in until told otherwise, and says the reports it is given.
class FakeShuttle : public ShuttleDevice {
    Q_OBJECT
public:
    using ShuttleDevice::ShuttleDevice;
    bool connected() const override { return m_on; }
    void plug(bool on) {
        m_on = on;
        emit connectedChanged();
    }
    /// It is the one with this serial on the FakeBus, from now on.
    void follow(const QString &serial);
    void say(const QByteArray &r) { emit report(r); }

private:
    bool m_on = true;
};

class HidShuttle : public ShuttleDevice {
    Q_OBJECT
public:
    explicit HidShuttle(const QString &serial, QObject *parent = nullptr);
    /// Those plugged in now. On any thread.
    static QList<Plugged> found(QString &problem);
    ~HidShuttle() override;
    bool connected() const override { return m_connected; }
    QString problem() const override;

private:
    void run();
    void tell(bool connected, const QString &problem);

    const QString m_serial;
    QThread *m_thread = nullptr;
    std::atomic<bool> m_stop{false}, m_connected{false};
    mutable QMutex m_lock;
    QString m_problem; // guarded by m_lock
};
