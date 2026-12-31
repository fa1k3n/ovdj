#pragma once
// Another device is let in (#764), in Setup › OV DJ Engine: a QR code that lets a phone in, and the PIN (OvcpClient's). The code
// is asked for when it is shown, made again when it runs out, and nothing of it is kept.

#include <QObject>
#include <QTimer>
#include <QVariantMap>

class OvcpClient;
struct OvcpMessage;

class LetIn : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool open MEMBER m_open NOTIFY changed)
    /// {qr (rows of '0' and '1'), minutes, by}: lets one phone in, by this computer's name for Engine ("" for the computer that Engine runs on). Empty: an Engine
    /// that is no box has none.
    Q_PROPERTY(QVariantMap link MEMBER m_link NOTIFY changed)
    Q_PROPERTY(bool readonly MEMBER m_readonly WRITE setReadonly NOTIFY changed)
    /// Who came in by the code; the next one gets another.
    Q_PROPERTY(QString came MEMBER m_came NOTIFY changed)

public:
    explicit LetIn(OvcpClient *client, QObject *parent = nullptr);

    void setReadonly(bool on);
    /// Also for one more, when somebody has come.
    Q_INVOKABLE void show();
    Q_INVOKABLE void hide();

signals:
    void changed();

private:
    void askLink();

    OvcpClient *m_client;
    QTimer m_again;
    bool m_open = false, m_readonly = false;
    QVariantMap m_link;
    QString m_came;
    /// Which of the questions is the last one: an answer to another is too late.
    int m_asked = 0;
};
