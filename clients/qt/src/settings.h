#pragma once
// What this computer remembers: the skin, cover art on or off, and where the engine is (DC-02, DC-10, DC-11).

#include <QObject>
#include <QSettings>
#include <QStringList>

class Settings : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString skin READ skin WRITE setSkin NOTIFY skinChanged)
    Q_PROPERTY(bool covers READ covers WRITE setCovers NOTIFY coversChanged)
    Q_PROPERTY(QString engineUrl READ engineUrl WRITE setEngineUrl NOTIFY engineUrlChanged)
    Q_PROPERTY(QStringList skins READ skins CONSTANT)

public:
    static inline const QString DefaultUrl = QStringLiteral("ws://127.0.0.1:7878/ws");

    explicit Settings(QObject *parent = nullptr);

    QString skin() const { return m_skin; }
    /// Ignores a skin that doesn't exist.
    void setSkin(const QString &skin);
    bool covers() const { return m_covers; }
    void setCovers(bool on);
    QString engineUrl() const { return m_url; }
    /// Accepts host, host:port or a ws:// URL; anything else is ignored.
    void setEngineUrl(const QString &url);
    QStringList skins() const { return {"lcars", "solarized-dark", "solarized-light"}; }

    /// "nuc.local" → "ws://nuc.local:7878/ws"; empty when it cannot be an engine address.
    static QString normalizeUrl(const QString &text);

signals:
    void skinChanged();
    void coversChanged();
    void engineUrlChanged();

private:
    QSettings m_store;
    QString m_skin;
    bool m_covers;
    QString m_url;
};
