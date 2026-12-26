#pragma once
// A MIDI controller on USB (#273), known by its name and serial number (#435), and found again after it was pulled out. It says what is pressed and moved, and takes messages for its lights. Behind MidiDevice, so the tests and the
// automation port use a fake one. Linux: the ALSA sequencer, on a thread of its own. Windows: winmm.

#include "devices.h"

#include <QList>
#include <QObject>
#include <memory>

class MidiDevice : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    virtual bool connected() const = 0;
    /// What the controller calls itself, "" while none is plugged in.
    virtual QString name() const = 0;
    /// Why MIDI cannot be used, in words; empty when it can.
    virtual QString problem() const { return {}; }
    /// A note (0x90), control change (0xB0) or pitch bend (0xE0) message: status with the channel, and two values of 0–127.
    virtual void send(int status, int a, int b) = 0;

    /// The controller with this serial (Plugged::serial), or one in memory with OVDJ_MIDI_DEVICE=fake (the Robot tests).
    static MidiDevice *make(const QString &serial);

signals:
    /// Delivered on the owner's thread.
    void connectedChanged();
    void message(int status, int a, int b);
};

/// A controller in memory: plugged in until told otherwise, keeps what was sent to it.
class FakeMidi : public MidiDevice {
    Q_OBJECT
public:
    using MidiDevice::MidiDevice;
    bool connected() const override { return m_on; }
    QString name() const override { return m_on ? m_name : QString(); }
    /// It is the one with this serial on the FakeBus, from now on.
    void follow(const QString &serial);
    void send(int status, int a, int b) override { sent << QList<int>{status, a, b}; }
    void plug(bool on) {
        m_on = on;
        emit connectedChanged();
    }
    void press(int status, int a, int b) { emit message(status, a, b); }
    void setName(const QString &name) { m_name = name; }

    QList<QList<int>> sent;

private:
    bool m_on = true;
    QString m_name = QStringLiteral("Test controller");
};

class SystemMidi : public MidiDevice {
    Q_OBJECT
public:
    explicit SystemMidi(const QString &serial, QObject *parent = nullptr);
    /// Those plugged in now. On any thread.
    static QList<Plugged> found(QString &problem);
    ~SystemMidi() override;
    bool connected() const override;
    QString name() const override;
    QString problem() const override;
    void send(int status, int a, int b) override;

    struct Private;

private:
    std::unique_ptr<Private> d;
};
