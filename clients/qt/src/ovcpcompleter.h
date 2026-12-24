#pragma once
// Tab completion for the OVCP terminal (DC-20): command names, subcommands and keywords from the grammar of
// ovcp/src/line.rs, and values from what the server said: lane addresses (also by a lane's name), channels,
// clips (also a streaming track by its title or artist, #42), match event ids and session names.

#include <QObject>
#include <QPair>
#include <QStringList>
#include <QVariantMap>

class OvcpClient;

class OvcpCompleter : public QObject {
    Q_OBJECT
public:
    struct Sources {
        /// address, name
        QList<QPair<QString, QString>> lanes;
        QStringList channels;
        /// The server has headphones (#215).
        bool pfl = false;
        QStringList clips;
        /// id, type
        QList<QPair<QString, QString>> events;
        QStringList sessions;
        /// clip, title, artist: what the server said of a clip (streaming tracks, and files asked about with CINF)
        struct Track {
            QString clip;
            QString title;
            QString artist;
        };
        QList<Track> tracks;
    };
    struct Candidate {
        /// What goes into the line, quoted when it needs it.
        QString insert;
        /// A word about it: a lane's name, a command's parameters, an event's type, a file's title, a track's clip.
        QString hint;
        /// What the list shows instead of `insert` (a streaming track's "title – artist"); empty: `insert`.
        QString label;
        /// More it is found by: what is typed may begin any word of it (a clip's title and artist).
        QString words;
    };
    struct Result {
        /// The line after completing: the one candidate and a space, or the candidates' common beginning.
        QString line;
        int cursor = 0;
        /// Every candidate that fits what is typed (more than one: show them).
        QList<Candidate> candidates;
        /// Where the word being completed starts; a candidate replaces the text from there to the cursor.
        int start = 0;
    };

    explicit OvcpCompleter(OvcpClient *client = nullptr, QObject *parent = nullptr);

    static Result complete(const QString &line, int cursor, const Sources &sources);
    /// The line with one candidate put in place of the word being completed, and a space after it.
    static QPair<QString, int> apply(const QString &line, int cursor, int start, const QString &insert);
    Sources sources() const;

    /// For QML: {line, cursor, start, candidates: [{insert, hint, label}]}.
    Q_INVOKABLE QVariantMap completeLine(const QString &line, int cursor) const;
    Q_INVOKABLE QVariantMap applyCandidate(const QString &line, int cursor, int start, const QString &insert) const;

private:
    OvcpClient *m_client;
};
