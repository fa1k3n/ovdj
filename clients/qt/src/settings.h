#pragma once
// What this computer remembers: the skin, cover art on or off (DC-10, DC-11), where the OVCP server is and the name
// the client gives it (DC-16), and the controllers added in Setup (#435).

#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QSettings>
#include <QSize>
#include <QStringList>
#include <optional>

/// The folder that holds ovdj-desktop/desktop.ini: ~/.config, and on Windows %APPDATA%.
QString settingsFolder();
/// The app's files under its old names go to its own places once, when those are not there yet. Puckspin (#254, DC-108): the
/// folder configDir/puckspin (settings, pairing, the deck's old file) and the presets' folder documentsDir/Puckspin. RinkDJ
/// (#136, DC-67): desktop.ini and deck.json in configDir/rinkdj, and documentsDir/RinkDJ; the engine's file there is left to
/// it. The settings hold the path of the loaded preset: it is changed with its folder. What was moved, to be told.
QStringList moveOldNames(const QString &configDir, const QString &documentsDir);

class Settings : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString skin READ skin WRITE setSkin NOTIFY skinChanged)
    Q_PROPERTY(bool tourSeen READ tourSeen WRITE setTourSeen NOTIFY tourSeenChanged)
    Q_PROPERTY(bool fullScreen READ fullScreen WRITE setFullScreen NOTIFY fullScreenChanged)
    /// The height of every lane in the timeline, px.
    Q_PROPERTY(int laneHeight READ laneHeight WRITE setLaneHeight NOTIFY laneHeightChanged)
    /// Planning's drawer of songs is open.
    Q_PROPERTY(bool library READ library WRITE setLibrary NOTIFY libraryChanged)
    /// Media's column of lanes is shown (#132), and how much of its room the song's waveform takes, %.
    Q_PROPERTY(bool mediaLanes READ mediaLanes WRITE setMediaLanes NOTIFY mediaLanesChanged)
    Q_PROPERTY(int songHeight READ songHeight WRITE setSongHeight NOTIFY songHeightChanged)
    /// The song list (#134): "list", "covers" or "grid"; by "artist", "name", "length", "tempo" or "added", and the other way.
    Q_PROPERTY(QString songView READ songView WRITE setSongView NOTIFY songViewChanged)
    Q_PROPERTY(QString songSort READ songSort WRITE setSongSort NOTIFY songSortChanged)
    Q_PROPERTY(bool songDown READ songDown WRITE setSongDown NOTIFY songSortChanged)
    /// Planning's timeline instead of its covers (#98).
    Q_PROPERTY(bool timeline READ timeline WRITE setTimeline NOTIFY timelineChanged)
    Q_PROPERTY(bool covers READ covers WRITE setCovers NOTIFY coversChanged)
    /// Setup's tab last open (#140).
    Q_PROPERTY(QString setupTab READ setupTab WRITE setSetupTab NOTIFY setupTabChanged)
    Q_PROPERTY(QStringList skins READ skins CONSTANT)
    /// The language of the texts (DC-110): "sv", "en", or empty for the computer's
    Q_PROPERTY(QString language READ language WRITE setLanguage NOTIFY languageChanged)
    /// The one the computer's gives: what "as the computer" means here (#434)
    Q_PROPERTY(QString computerLanguage READ computerLanguage CONSTANT)
    /// What plays moves with the beat (#406).
    Q_PROPERTY(bool beat READ beat WRITE setBeat NOTIFY beatChanged)
    /// The headphones are heard on this computer (#90), and on which output ("": the system's own choice).
    Q_PROPERTY(bool listenHere READ listenHere WRITE setListenHere NOTIFY listenChanged)
    Q_PROPERTY(QString listenOutput READ listenOutput NOTIFY listenChanged)
    /// The emergency songs (#404): files of this computer's, and the output they are played on ("": the system's own choice).
    Q_PROPERTY(QStringList localBreaks READ localBreaks WRITE setLocalBreaks NOTIFY localChanged)
    Q_PROPERTY(QString localGoal READ localGoal WRITE setLocalGoal NOTIFY localChanged)
    Q_PROPERTY(QString localOutput READ localOutput NOTIFY localChanged)
    /// This computer's microphone is for Announce (#158): which ("": the system's own choice), how much it is raised and what is
    /// too quiet to be sent, dB, and the arena's channel it goes to (0: the first).
    Q_PROPERTY(bool micOn READ micOn WRITE setMicOn NOTIFY micChanged)
    Q_PROPERTY(QString micInput READ micInput NOTIFY micChanged)
    Q_PROPERTY(int micGain READ micGain WRITE setMicGain NOTIFY micChanged)
    Q_PROPERTY(int micGate READ micGate WRITE setMicGate NOTIFY micChanged)
    Q_PROPERTY(int micChannel READ micChannel WRITE setMicChannel NOTIFY micChanged)
    Q_PROPERTY(QString ovcpAddress READ ovcpAddress WRITE setOvcpAddress NOTIFY ovcpAddressChanged)

public:
    static inline const QString DefaultOvcp = QStringLiteral("127.0.0.1:5270");

    explicit Settings(QObject *parent = nullptr);

    QString skin() const { return m_skin; }
    /// Ignores a skin that doesn't exist.
    void setSkin(const QString &skin);
    int laneHeight() const { return m_laneHeight; }
    void setLaneHeight(int px);
    bool library() const { return m_library; }
    void setLibrary(bool on);
    bool mediaLanes() const { return m_mediaLanes; }
    void setMediaLanes(bool on);
    int songHeight() const { return m_songHeight; }
    void setSongHeight(int percent);
    QString songView() const { return m_songView; }
    void setSongView(const QString &view);
    QString songSort() const { return m_songSort; }
    void setSongSort(const QString &sort);
    bool songDown() const { return m_songDown; }
    void setSongDown(bool down);
    bool timeline() const { return m_timeline; }
    void setTimeline(bool on);
    bool covers() const { return m_covers; }
    void setCovers(bool on);
    /// Setup's tab: "server", "sound", "game", "venues", "controllers", "spotify" or "look". Ignores any other.
    QString setupTab() const { return m_setupTab; }
    void setSetupTab(const QString &tab);
    /// The app's looks. One from before (LCARS, Solarized) becomes the one of these nearest to it.
    QStringList skins() const { return {"dark", "light"}; }
    QString language() const { return m_language; }
    void setLanguage(const QString &language);
    static QString computerLanguage();
    /// Without the desktop's window frame (key `full-screen`).
    bool fullScreen() const { return m_fullScreen; }
    void setFullScreen(bool on);
    /// The first-time tour (#295) was gone through or skipped (key `tour-seen`): it does not start by itself again.
    bool tourSeen() const { return m_tourSeen; }
    void setTourSeen(bool on);
    /// The controllers added in Setup › Controllers (key `controllers`), each as Control::json() has it. Controls keeps them.
    QJsonArray controllers() const;
    void setControllers(const QJsonArray &all);
    bool beat() const { return m_beat; }
    void setBeat(bool on);
    /// The OVCP server, "host:port" (key `ovcp` in desktop.ini; 127.0.0.1:5270 by default, also for a value that
    /// cannot be one). Settings › Server changes it.
    QString ovcpAddress() const { return m_ovcp; }
    /// "host" or "host:port" (5270 then); anything else is ignored.
    void setOvcpAddress(const QString &address);
    /// Can it be an OVCP server's address ("host" or "host:port", not `off`)?
    Q_INVOKABLE static bool ovcpValid(const QString &address);
    /// The name the client says HELLO with (key `ovcp-name`); empty for the default, desktop-<hostname>.
    QString ovcpName() const { return m_ovcpName; }

    /// What KitUpdate keeps (#490): the kit seen last, the release found, and which notices were seen.
    QVariantMap kitUpdate() const { return m_store.value("kit-update").toMap(); }
    void setKitUpdate(const QVariantMap &m) { m_store.setValue("kit-update", m); }

    /// The guide of a kit's first start was skipped here (#641).
    bool kitGuideSkipped() const { return m_store.value("kit-guide-skipped").toBool(); }
    void setKitGuideSkipped(bool on) { on ? m_store.setValue("kit-guide-skipped", true) : m_store.remove("kit-guide-skipped"); }

    QStringList localBreaks() const { return m_store.value("local-breaks").toStringList(); }
    void setLocalBreaks(const QStringList &files);
    QString localGoal() const { return m_store.value("local-goal").toString(); }
    void setLocalGoal(const QString &file);
    QString localOutput() const { return m_store.value("local-output").toString(); }
    QString localOutputName() const { return m_store.value("local-output-name").toString(); }
    Q_INVOKABLE void setLocalOutput(const QString &id, const QString &name);
    bool listenHere() const { return m_store.value("listen", false).toBool(); }
    void setListenHere(bool on);
    QString listenOutput() const { return m_store.value("listen-output").toString(); }
    QString listenOutputName() const { return m_store.value("listen-output-name").toString(); }
    Q_INVOKABLE void setListenOutput(const QString &id, const QString &name);

    bool micOn() const { return m_store.value("mic", false).toBool(); }
    void setMicOn(bool on) { setMic("mic", on); }
    QString micInput() const { return m_store.value("mic-input").toString(); }
    QString micInputName() const { return m_store.value("mic-input-name").toString(); }
    Q_INVOKABLE void setMicInput(const QString &id, const QString &name);
    int micGain() const { return qBound(-20, m_store.value("mic-gain", 0).toInt(), 30); }
    void setMicGain(int db) { setMic("mic-gain", qBound(-20, db, 30)); }
    int micGate() const { return qBound(-70, m_store.value("mic-gate", -45).toInt(), -10); }
    void setMicGate(int db) { setMic("mic-gate", qBound(-70, db, -10)); }
    int micChannel() const { return m_store.value("mic-channel", 0).toInt(); }
    void setMicChannel(int c) { setMic("mic-channel", c); }

signals:
    void listenChanged();
    void localChanged();
    void micChanged();
    void skinChanged();
    void languageChanged();
    void fullScreenChanged();
    void tourSeenChanged();
    void coversChanged();
    void timelineChanged();
    void setupTabChanged();
    void libraryChanged();
    void mediaLanesChanged();
    void songHeightChanged();
    void songViewChanged();
    void songSortChanged();
    void laneHeightChanged();
    void beatChanged();
    void ovcpAddressChanged();

private:
    void controllersFromBefore();
    void setMic(const QString &key, const QVariant &v);
    QSettings m_store;
    QString m_skin;
    QString m_language;
    bool m_fullScreen;
    bool m_tourSeen;
    bool m_covers;
    bool m_timeline;
    bool m_library;
    bool m_mediaLanes;
    int m_songHeight;
    QString m_setupTab;
    QString m_songView, m_songSort;
    bool m_songDown;
    int m_laneHeight;
    bool m_beat;
    QString m_ovcp;
    QString m_ovcpName;
};
