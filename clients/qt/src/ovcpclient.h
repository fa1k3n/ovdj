#pragma once
// The desktop app's one OVCP connection (DC-16): ovcp/OVCP.md and ovcp/tests/sessions/*.ovcp are the protocol.
// TCP to the OVCP server (5270 by default); HELLO 0.1 with this computer's name, SUBSCRIBE, and a cache of what the
// server says: the state (lanes, match, session), the clips (CLS), the sessions (SESSION LIST) and the titles and
// artists of streaming tracks (STREAMING TRACKS, STREAMING LINK and CINF replies, #42). Every line sent
// carries a REQ id, so each reply finds its command; it reconnects by itself. The OVCP terminal (DC-17) is a view
// onto it: it shows sentLine and received, and sends through request.
// The server closes a connection that is silent for 15 s: a keepalive PING goes every 5 s, and a connection whose
// PING has no reply within 10 s is taken as dead (dropped, connected again, HELLO and SUBSCRIBE again).
// A box is spoken to encrypted (#664): on port 5273, or where its HELLO says. Its certificate is its own, so its key is remembered with the
// pairing: with another key nothing is sent, and a box with a key is never spoken to in plain text. The server on this computer is.

#include "ovcpline.h"
#include "util.h"

#include <QElapsedTimer>
#include <QHash>
#include <QSet>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QStringList>
#include <QSslSocket>
#include <QTimer>
#include <QVariantMap>
#include <functional>

/// Lines to messages: 101 and 201 are followed by one line, 400 by the line echoed, 200 by lines up to an empty one.
class OvcpFramer {
public:
    /// Takes one line (without its line end). True when it completed a message, then in `out`.
    bool feed(const QString &line, OvcpMessage *out);
    void reset();

private:
    enum Want { Head, One, List };
    Want m_want = Head;
    OvcpMessage m_cur;
};

class OvcpClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString address READ address NOTIFY addressChanged)
    Q_PROPERTY(QString name READ name NOTIFY addressChanged)
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    /// What the server lets this computer do (#208): "full", "readonly", "none" (it must be paired first), "" (not said yet).
    Q_PROPERTY(QString access READ access NOTIFY accessChanged)
    /// Its role there (#846): "admin", "dj", "volunteer" or "viewer"; "" while it is not let in.
    Q_PROPERTY(QString role READ role NOTIFY accessChanged)
    /// The server lets it see the list of what was played, and what else is for an admin (#232).
    Q_PROPERTY(bool admin READ admin NOTIFY accessChanged)
    /// This computer has a token for the server at `address`.
    Q_PROPERTY(bool paired READ paired NOTIFY accessChanged)
    /// Why the last PIN was not taken.
    Q_PROPERTY(QString pairError READ pairError NOTIFY accessChanged)
    /// The server takes no PIN for a while, after too many wrong ones. It does not say how long: 5 minutes here, then it may be tried.
    Q_PROPERTY(bool pairClosed READ pairClosed NOTIFY pairClosedChanged)
    /// Who is logged in on this computer (#925); empty: nobody by a name of their own.
    Q_PROPERTY(QString user READ user NOTIFY accessChanged)
    /// A box: a PIN lets this computer in for a time only (#770), and whether there is a password (#763).
    Q_PROPERTY(bool lends READ lends NOTIFY accessChanged)
    Q_PROPERTY(bool takesPassword READ takesPassword NOTIFY accessChanged)
    /// What answers at `address` has another key than the box that this computer was paired with: nothing is sent to it.
    Q_PROPERTY(bool stranger READ stranger NOTIFY strangerChanged)
    /// The address of the last server that let this computer in since the start; empty: none has.
    Q_PROPERTY(QString before READ before NOTIFY accessChanged)
    /// The PIN for another screen, as asked for with askPin(): {pin, minutes}; an empty pin: closed for those minutes.
    Q_PROPERTY(QVariantMap pin READ pin NOTIFY pinChanged)
    Q_PROPERTY(QStringList clips READ clips NOTIFY clipsChanged)
    Q_PROPERTY(QStringList sessions READ sessions NOTIFY sessionsChanged)
    Q_PROPERTY(int tracksRev READ tracksRev NOTIFY tracksChanged)

public:
    static constexpr quint16 DefaultPort = Util::OvcpPort;
    /// Where a box takes encrypted connections, when it has not said another one.
    static constexpr quint16 SecurePort = 5273;
    static inline const QString Protocol = QStringLiteral("0.1");
    using Callback = std::function<void(const OvcpMessage &)>;

    explicit OvcpClient(QObject *parent = nullptr);
    ~OvcpClient() override;

    /// The HELLO name of this computer: "desktop-<hostname>", the same at every start.
    static QString defaultName();

    QString address() const { return m_address; }
    /// Connects there (again); ignored when it is not an address.
    void setAddress(const QString &address);
    /// Read the whole state again, such as in another language (DC-110).
    void askState();
    QString name() const { return m_name; }
    void setName(const QString &name);
    bool connected() const { return m_connected; }
    QString access() const { return m_access; }
    QString role() const { return m_role; }
    /// It has the role `least`, or one that may more.
    bool may(const QString &least) const;
    /// Engine knows roles. One from before reads `PAIR ROLE DJ` as a wrong PIN: it is never sent there.
    bool hasRoles() const { return m_hasRoles; }
    bool admin() const { return m_admin; }
    /// The name it was paired under with the server at `address`; empty: it is not.
    QString pairedName() const { return known().value("name").toString(); }
    /// Where the server sends sound to desks (/sound, #90), 0: it does not. With the host of the address.
    quint16 soundPort() const { return m_soundPort; }
    QString host() const { return m_host; }
    /// What is remembered of an Engine this computer was let in by, and the addresses of all of them.
    QJsonObject pairingOf(const QString &address) const { return m_pairings.value(address).toObject(); }
    QStringList pairedAddresses() const { return m_pairings.keys(); }
    bool paired() const { return !known().value("token").toString().isEmpty(); }
    bool stranger() const { return m_stranger; }
    /// It was wiped, or is another one: forget the key and pair anew.
    Q_INVOKABLE void acceptStranger();
    /// The box's key, SHA-256 as hex, when this connection is encrypted; else empty. What opens a connection of its own there checks it.
    QString key() const { return m_secure && m_connected ? m_key : QString(); }
    /// The box's encrypted web port, for /update; 0: this connection is in plain text.
    quint16 secureWebPort() const { return key().isEmpty() ? 0 : m_secureWeb; }
    /// As if the server were on another computer; for tests.
    void setElsewhere() { m_elsewhere = true; }
    /// The key in a certificate, as `key()` has it: of its SubjectPublicKeyInfo, so that a certificate made anew has the same one.
    static QString keyOf(const QByteArray &certificate);
    QString pairError() const { return m_pairError; }
    /// How long no PIN is tried after too many wrong ones; for tests.
    void setPairWait(int ms) { m_pairClosed.setInterval(ms); }
    bool pairClosed() const { return m_pairClosed.isActive(); }
    bool lends() const { return m_lends; }
    bool takesPassword() const { return m_takesPassword; }
    QString user() const { return m_user; }
    QString before() const { return m_before; }
    QVariantMap pin() const { return m_pin; }
    /// The token for the server at `address`, empty without one; for what opens a connection of its own there.
    QString token() const { return known().value("token").toString(); }
    /// Where the tokens are kept: address → {name, token, key, secure} (the last two for a box), readable by this user only. Before start().
    void setPairingFile(const QString &path);
    /// Pairs this computer with the PIN the server shows. Spaces in it do not matter.
    Q_INVOKABLE void pair(const QString &pin);
    /// The same with a password, a user's own or, without a name, the engine's: this computer keeps its token, never the password. One that is
    /// paired already is logged in as somebody else, and keeps its name.
    Q_INVOKABLE void pairByPassword(const QString &password, const QString &user = {});
    /// The server forgets this computer, and this computer its token.
    Q_INVOKABLE void unpair(const Callback &refused = {});
    /// The PIN for another screen, into `pin`; hidePin() puts it away.
    Q_INVOKABLE void askPin(const QString &role = {});
    Q_INVOKABLE void hidePin();
    void start();
    void stop();
    /// Not connected: another try at once, and not when the one that is under way has given up.
    void tryNow();

    /// Sends one line with a new REQ id (or its own `REQ id`); the reply goes to `done`. The id, or empty when not
    /// connected (nothing is sent then).
    QString request(const QString &line, Callback done = {});
    /// Hands what was sent to the system now: for a last command before the connection is closed.
    void flush() { m_socket.flush(); }
    /// The same, from QML and the terminal.
    Q_INVOKABLE QString send(const QString &line) { return request(line); }
    /// The next REQ id: a prefix from the start time, so ids are not reused after a restart (the server remembers
    /// replies by name for 60 s and would answer a reused id without running the command).
    QString nextReq();
    /// The keepalive: a PING every `everyMs`, and the connection dropped when one has no reply within `deadMs`.
    void setKeepalive(int everyMs, int deadMs);
    /// How long a line may be on its way with nothing heard, before the connection is thrown away with it (#608).
    void setLate(int ms);
    /// Asks for what the channels sound like (`spectrum`), on this connection and those after it.
    void listen();

    /// The state from SUBSCRIBE, kept up to date by the events (without seq and rev).
    QJsonObject state() const { return m_state; }
    QStringList clips() const { return m_clips; }
    /// The venues' songs that are not in the music folder (#178): `venue:…`.
    QStringList venueClips() const { return m_venueClips; }
    static bool isVenue(const QString &clip) { return clip.startsWith("venue:"); }
    /// A clip's length in ms from CLS (or, for a streaming track, from what the server said of it), 0 when unknown.
    qint64 clipLength(const QString &clip) const { return m_clipLen.contains(clip) ? m_clipLen.value(clip) : isVenue(clip) ? m_facts.value(clip).length : m_tracks.value(clip).length; }
    /// A streaming track's title and artist when known (else an empty title).
    /// The streaming tracks known, in order of title.
    QStringList trackClips() const;
    QString trackTitle(const QString &clip) const { return isVenue(clip) ? m_facts.value(clip).title : m_tracks.value(clip).title; }
    QString trackArtist(const QString &clip) const { return isVenue(clip) ? m_facts.value(clip).artist : m_tracks.value(clip).artist; }
    /// A song's cover address: a streaming track's when the server gave one (#82); for a file `clip:<clip>`, which
    /// Covers asks the server for. Else empty.
    Q_INVOKABLE QString trackArt(const QString &clip) const;
    /// Goes up whenever titles or covers are learned, for bindings that use trackArt().
    int tracksRev() const { return m_tracksRev; }
    QStringList sessions() const { return m_sessions; }
    /// SESSION LIST as the server gave it, newest first: {name, saved, game, score, home, away, songs, lanes}.
    QJsonArray sessionList() const { return m_sessionList; }

    struct Lane {
        QString address;
        QString name;
    };
    /// A clip's title and artist, as the server gave them (STREAMING TRACKS, STREAMING LINK, CINF).
    struct Track {
        QString clip;
        QString title;
        QString artist;
        qint64 length = 0;
        QString art;
        qint64 added = 0;
        bool away = false;
    };
    /// What the server knows of a file (MEDIA LIST, #134); a Spotify track has only `added`.
    struct Facts {
        QString title, artist, style;
        int tempo = 0;
        qint64 added = 0;
        /// Not at the venue planned for (#178).
        bool away = false;
        /// The Spotify track confirmed for it, and for a venue's song its length.
        QString spotify = {};
        qint64 length = 0;
        /// Planned at home with a version of another length: its points are to be checked (#179).
        bool check = false;
    };
    Facts facts(const QString &clip) const {
        if (const auto t = m_tracks.constFind(clip); t != m_tracks.cend() && clip.startsWith("spotify:"))
            return {t->title, t->artist, {}, 0, t->added, t->away};
        return m_facts.value(clip);
    }
    /// Every clip whose title is known, by title.
    QList<Track> tracks() const;
    /// Learn titles from a reply: `201 STREAMING` with a link's tracks, `201 CINF`, `200 STREAMING` (the list).
    void learnTracks(const OvcpMessage &m);

    /// Every lane, in channel and layer order.
    QList<Lane> lanes() const;
    QStringList channels() const;
    /// The venue has headphones, the PFL bus (#215).
    bool hasPfl() const { return m_state.contains("pfl"); }
    /// The match's events, oldest first: id and type.
    QList<QPair<QString, QString>> matchEvents() const;

signals:
    void addressChanged();
    void connectedChanged();
    void accessChanged();
    /// The PIN was not taken, for the reason in `pairError`: after each try, also when the reason is the same.
    void pairRefused();
    /// This computer has just been let in, also as somebody else than before.
    void letIn();
    void pairClosedChanged();
    void pinChanged();
    void strangerChanged();
    void stateChanged();
    void clipsChanged();
    void sessionsChanged();
    void tracksChanged();
    /// Styles, tempos and the like of the files are known, or news; tempos being measured come together, once a second.
    void factsChanged();
    /// A line written, without its REQ tag; `req` is the tag's id; `keepalive` for the keepalive PING.
    void sentLine(const QString &line, const QString &req, bool keepalive);
    /// A whole message read.
    void received(const OvcpMessage &message);
    /// Something about the connection, in words: connecting, connected, lost.
    void notice(const QString &text);
    void event(const QString &name, const QJsonObject &body);
    /// What a channel sounds like now (topic SPECTRUM): band levels 0 to 99, 25 times a second. Not among the events.
    void spectrum(int channel, const QList<int> &bands);
    /// How loud a channel is (#109): short-term LUFS and the peak in dBFS, NaN when nothing measured sounds.
    void loudness(int channel, double lufs, double peak);
    /// The SUBSCRIBE reply's state (without seq and rev): after every (re)connect.
    void subscribed(const QJsonObject &state);

private:
    void open();
    QJsonObject known() const { return m_pairings.value(m_address).toObject(); }
    /// The port for an encrypted connection, 0: there is none to try. `sure`: there is, and plain text will not do.
    quint16 securePort(bool *sure) const;
    /// The connection is encrypted: whose is it?
    void onEncrypted();
    void setStranger(bool on);
    void keepPairings();
    void onConnected();
    void hello();
    void openPairing();
    void begin();

    void setAccess(const QString &access, const QString &error = {});
    /// From HELLO's reply and PAIR's: access, role and admin in one.
    void setRights(const QString &access, const QJsonObject &said);
    void setAdmin(bool on);
    void setPairing(const QString &name, const QString &token);
    /// Close the connection, with what was sent last on its way.
    void leave();
    void onLost();
    void onReadyRead();
    void handle(OvcpMessage m);
    void applyEvent(const QString &name, QJsonObject body);
    void refreshClips();
    void refreshFacts();
    void refreshSessions();
    void refreshTracks();
    /// Ask for the tracks again when an event names a streaming track not known yet (once per track).
    void noteClips(const QJsonObject &body);
    void setOfLane(const QString &layer, const QString &key, const QJsonValue &v);
    void keepalive();
    void ping();
    /// What is sent and not known to be there: after a while asked for, and then thrown away (#608).
    void checkSent();
    /// The connection is dead: closed so that nothing still on its way is ever sent.
    void giveUp(int silentMs);
    QString send(const QString &line, Callback done, bool keepalive);

    QSslSocket m_socket;
    /// This connection is encrypted, or being so; with this key, and the box's encrypted web port.
    bool m_secure = false;
    QString m_key;
    quint16 m_secureWeb = 0;
    /// Boxes that have said on which port they take encrypted connections.
    QHash<QString, quint16> m_said;
    /// Encrypted and plain are tried in turn until it is known which: this is the second of them, and what was right the last time.
    bool m_second = false;
    QString m_plainBefore;
    QTimer m_agree;
    bool m_stranger = false, m_elsewhere = false;
    QTimer m_retry;
    QTimer m_ping;
    int m_deadMs = 10000;
    /// Lines sent, by REQ id and when, that no reply has shown to be there: a reply shows it for all before it too.
    QList<std::pair<QString, qint64>> m_onTheWay;
    QTimer m_check;
    int m_lateMs = 3000;
    QElapsedTimer m_clock;
    /// When something last came from the server, by m_clock.
    qint64 m_heard = 0;
    /// The keepalive PING waiting for its reply, and since when.
    QString m_pingReq;
    qint64 m_pingSent = 0;
    int m_backoff = 500;
    bool m_running = false;
    bool m_listen = false;
    bool m_connected = false;
    QString m_address, m_host, m_name;
    QString m_access, m_role, m_pairError, m_before;
    QTimer m_pairClosed;
    /// The PIN that was sent and has no answer yet (#1044), to the Engine at `address` with this key (none in plain text).
    struct Asked {
        QString line, req, address, key;
        bool secure = false;
        qint64 at = 0;
    } m_askedIn;
    bool sendPin();
    bool m_lends = false, m_takesPassword = false;
    QString m_user;
    bool m_admin = false, m_hasRoles = false;
    int m_pinAsked = 0;
    quint16 m_soundPort = 0;
    bool m_begun = false; // SUBSCRIBE is sent on this connection
    QVariantMap m_pin;
    QString m_pairFile;
    QJsonObject m_pairings;
    quint16 m_port = DefaultPort;
    OvcpFramer m_framer;
    QString m_reqPrefix;
    quint64 m_reqCount = 0;
    QHash<QString, Callback> m_pending;
    QJsonObject m_state;
    QStringList m_clips, m_venueClips, m_sessions;
    QJsonArray m_sessionList;
    QHash<QString, qint64> m_clipLen;
    QHash<QString, Track> m_tracks;
    QHash<QString, Facts> m_facts;
    QTimer m_factsSoon, m_more;
    int m_tracksRev = 0;
    /// Streaming tracks an event named before they were known: asked about once.
    QSet<QString> m_asked;
    bool m_tracksAsking = false;
};
