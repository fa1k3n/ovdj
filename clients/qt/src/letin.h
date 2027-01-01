#pragma once
// Another device is let in (#764), in Setup › OV DJ Engine: a QR code that joins Engine's own Wi-Fi, one that lets a phone in, and the
// PIN (OvcpClient's). The codes are asked for when they are shown, made again when they run out, and nothing of them is kept.

#include <QObject>
#include <QTimer>
#include <QVariantMap>

class OvcpClient;
struct OvcpMessage;

class LetIn : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool open MEMBER m_open NOTIFY changed)
    /// The Wi-Fi's code, as rows of '0' and '1', and its name; no `qr` where Engine is on somebody else's network, whose name is `venue`.
    Q_PROPERTY(QVariantMap wifi MEMBER m_wifi NOTIFY changed)
    /// {qr, minutes, by}: lets one phone in, by this computer's name for Engine ("" for the computer that Engine runs on). Empty: an Engine
    /// that is no box has none.
    Q_PROPERTY(QVariantMap link MEMBER m_link NOTIFY changed)
    /// What whoever comes may do (#846): "dj", "volunteer" or "viewer". Both the code and the PIN carry it.
    Q_PROPERTY(QString role MEMBER m_role WRITE setRole NOTIFY changed)
    /// The roles to choose from: [{is, name}], and what the chosen one may.
    Q_PROPERTY(QVariantList roles READ roles NOTIFY changed)
    Q_PROPERTY(QString says READ says NOTIFY changed)
    /// Who came in by the code; the next one gets another.
    Q_PROPERTY(QString came MEMBER m_came NOTIFY changed)

public:
    explicit LetIn(OvcpClient *client, QObject *parent = nullptr);

    void setRole(const QString &role);
    QVariantList roles() const;
    QString says() const;
    /// Also for one more, when somebody has come.
    Q_INVOKABLE void show();
    Q_INVOKABLE void hide();

signals:
    void changed();

private:
    void askWifi();
    void askLink();

    OvcpClient *m_client;
    QTimer m_again;
    bool m_open = false, m_lends = false; // it is a box, which lets in for a time
    QString m_role = "volunteer";
    QVariantMap m_wifi, m_link;
    QString m_came;
    /// Which of the questions is the last one: an answer to another is too late.
    int m_asked = 0;
};
