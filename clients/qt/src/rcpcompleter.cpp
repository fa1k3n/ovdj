#include "rcpcompleter.h"
#include "rcpclient.h"
#include "rcpline.h"

#include <QVariantList>

using Candidate = RcpCompleter::Candidate;
using Cands = QList<Candidate>;

namespace {

/// Commands and their parameters, for the hints.
const QList<QPair<QString, QString>> Commands = {
    {"LOADBG", "lane clip [SEEK ms] [MIX ms] [AT n] [REPLACE]"}, {"PLAY", "lane [clip] [SEEK ms] [MIX ms] [ALONGSIDE]"},
    {"PAUSE", "lane"}, {"RESUME", "lane"}, {"STOP", "lane [MIX ms]"}, {"CLEAR", "lane [n]"}, {"MOVE", "lane from to"},
    {"MIXER", "channel|lane DUCK|VOLUME|MASTERVOLUME|CURVE …"},
    {"START", "lane clip [ms]"}, {"LANE", "LIST|ADD|REMOVE|SET"}, {"SESSION", "INFO|LIST|SAVE|LOAD|NEW|DELETE"},
    {"MATCH", "INFO|SET|GAME|OVR|LOG|ROSTER|READ|UNREAD|GAMES"}, {"CLS", "[prefix]"}, {"CINF", "clip"},
    {"INFO", "[channel|lane]"}, {"SUBSCRIBE", "[STATE] [TIME] [MATCH]"}, {"UNSUBSCRIBE", ""}, {"PING", "[token]"},
    {"STREAMING", "[SPOTIFY [LOGIN|CODE url|LOGOUT] | LINK url]"}, {"VERSION", ""}, {"HELLO", "0.1 name"}, {"BYE", ""},
    {"REQ", "id command"},
};

Cands words(const QStringList &w) {
    Cands c;
    for (const QString &x : w)
        c << Candidate{x, {}};
    return c;
}

bool is(const QString &a, const char *b) { return a.compare(QLatin1String(b), Qt::CaseInsensitive) == 0; }

Cands lanes(const RcpCompleter::Sources &s) {
    Cands c;
    for (const auto &l : s.lanes)
        c << Candidate{l.first, l.second};
    return c;
}

Cands addrs(const RcpCompleter::Sources &s) { return words(s.channels) + lanes(s); }

Cands quoted(const QStringList &values) {
    Cands c;
    for (const QString &v : values)
        c << Candidate{RcpLine::quote(v), {}};
    return c;
}

/// The keywords that may come next among `opts` (each with one number after it), given the parameters so far.
Cands options(const QStringList &done, const QStringList &opts) {
    if (!done.isEmpty() && opts.contains(done.last().toUpper()))
        return {}; // a number comes next
    return words(opts);
}

/// A lane's settings after LANE ADD's name or LANE SET's lane: keyword and value pairs, each keyword once.
Cands laneSettings(const QStringList &done, const QStringList &keys) {
    if (done.size() % 2 == 1)
        return is(done.last(), "RESUME") || is(done.last(), "AUTO") || is(done.last(), "LOOP") ? words({"ON", "OFF"}) : Cands(); // a value comes next
    Cands out;
    for (const QString &k : keys)
        if (!done.contains(k, Qt::CaseInsensitive))
            out << Candidate{k, {}};
    return out;
}

/// The candidates for parameter number `a.size()` of a command, `a` being the parameters before it.
Cands next(const QString &cmd, const QStringList &a, const RcpCompleter::Sources &s) {
    const qsizetype n = a.size();
    const QString c = cmd.toUpper();
    if (c == "START")
        return n == 0 ? lanes(s) : n == 1 ? quoted(s.clips) : Cands();
    if (c == "LOADBG") {
        if (n < 2)
            return n == 0 ? lanes(s) : quoted(s.clips);
        // SEEK, MIX and AT take a number; REPLACE stands alone.
        QStringList done = a.mid(2);
        const bool replace = done.contains("REPLACE", Qt::CaseInsensitive);
        done.removeIf([](const QString &w) { return is(w, "REPLACE"); });
        if (!done.isEmpty() && QStringList({"SEEK", "MIX", "AT"}).contains(done.last().toUpper()))
            return {};
        Cands out = options(done, {"SEEK", "MIX", "AT"});
        if (!replace)
            out << Candidate{"REPLACE", {}};
        return out;
    }
    if (c == "PLAY") {
        if (n == 0)
            return lanes(s);
        if (n == 1)
            return quoted(s.clips) + words({"SEEK", "MIX", "ALONGSIDE"});
        // SEEK and MIX take a number; ALONGSIDE (mix with the channel instead of covering) stands alone.
        QStringList done = a.mid(1);
        const bool alongside = done.contains("ALONGSIDE", Qt::CaseInsensitive);
        done.removeIf([](const QString &w) { return is(w, "ALONGSIDE"); });
        if (!done.isEmpty() && QStringList({"SEEK", "MIX"}).contains(done.last().toUpper()))
            return {};
        Cands out = options(done, {"SEEK", "MIX"});
        if (!alongside)
            out << Candidate{"ALONGSIDE", {}};
        return out;
    }
    // Playback commands take one lane, as in CasparCG; CLEAR lane n takes entry n off the lane (a number).
    if (c == "PAUSE" || c == "RESUME" || c == "CLEAR" || c == "MOVE")
        return n == 0 ? lanes(s) : Cands();
    if (c == "STOP")
        return n == 0 ? lanes(s) : options(a.mid(1), {"MIX"});
    if (c == "INFO")
        return n == 0 ? addrs(s) : Cands();
    if (c == "CLS" || c == "CINF")
        return n == 0 ? quoted(s.clips) : Cands();
    if (c == "HELLO")
        return n == 0 ? words({RcpClient::Protocol}) : Cands();
    if (c == "SUBSCRIBE") {
        Cands out;
        for (const QString &t : {QString("STATE"), QString("TIME"), QString("MATCH")})
            if (!a.contains(t, Qt::CaseInsensitive))
                out << Candidate{t, {}};
        return out;
    }
    if (c == "MIXER") {
        if (n == 0)
            return addrs(s);
        if (n == 1)
            return a[0].contains('-') ? words({"VOLUME"}) : words({"DUCK", "MASTERVOLUME", "CURVE"});
        if (n == 2 && is(a[1], "CURVE"))
            return words({"LINEAR", "SQUARE", "LOG"});
        return {};
    }
    if (c == "LANE") {
        if (n == 0)
            return words({"LIST", "ADD", "REMOVE", "SET"});
        const QString sub = a[0].toUpper();
        if (sub == "LIST")
            return n == 1 ? words(s.channels) : Cands();
        if (sub == "REMOVE")
            return n == 1 ? lanes(s) : Cands();
        if (sub == "ADD")
            return n < 3 ? Cands() : laneSettings(a.mid(3), {"RESUME", "AUTO", "MIX", "LOOP"});
        if (sub == "SET")
            return n == 1 ? lanes(s) : laneSettings(a.mid(2), {"NAME", "RESUME", "AUTO", "MIX", "LOOP"});
        return {};
    }
    if (c == "SESSION") {
        if (n == 0)
            return words({"INFO", "LIST", "SAVE", "LOAD", "NEW", "DELETE"});
        const QString sub = a[0].toUpper();
        if ((sub == "SAVE" || sub == "LOAD" || sub == "DELETE") && n == 1)
            return quoted(s.sessions);
        if (sub == "SAVE" && n == 2)
            return words({"OVERWRITE"});
        if (sub == "LOAD" && n == 2)
            return words({"FRESH"});
        return {};
    }
    if (c == "STREAMING") {
        // The service, then what to ask it; only Spotify is built (#39).
        if (n == 0)
            return words({"SPOTIFY", "LINK"});
        if (n == 1 && is(a[0], "SPOTIFY"))
            return words({"LOGIN", "CODE", "LOGOUT"});
        return {};
    }
    if (c == "MATCH") {
        if (n == 0)
            return words({"INFO", "SET", "GAME", "OVR", "LOG", "ROSTER", "READ", "UNREAD", "GAMES"});
        const QString sub = a[0].toUpper();
        if ((sub == "READ" || sub == "UNREAD") && n == 1) {
            Cands out;
            for (const auto &e : s.events)
                out << Candidate{e.first, e.second};
            return out;
        }
        if (sub == "GAME" && n == 1)
            return words({"OFF"});
        if (sub == "OVR" && n == 1)
            return words({"ON", "OFF"});
        if (sub == "SET") {
            // keyword, value (SCORE has two)
            qsizetype i = 1;
            while (i < n) {
                const qsizetype take = is(a[i], "SCORE") ? 3 : 2;
                if (i + take > n)
                    return {}; // a value comes next
                i += take;
            }
            return words({"SCORE", "HOME", "AWAY", "PERIOD", "CLOCK"});
        }
        return {};
    }
    return {};
}

struct Word {
    QString value;
    int start;
};

/// The parameters before the cursor, each with where it starts, and whether the last one is still being typed.
QList<Word> words(const QString &text, bool *open) {
    QList<Word> out;
    QString cur;
    int start = 0;
    bool quoted = false, have = false;
    for (int i = 0; i < text.size(); ++i) {
        const QChar c = text[i];
        if (!have && !(c.isSpace() && !quoted))
            start = i;
        if (c == '\\') {
            if (i + 1 < text.size()) {
                const QChar x = text[++i];
                cur += x == 'n' ? QChar('\n') : x;
            }
            have = true;
        } else if (c == '"') {
            quoted = !quoted;
            have = true;
        } else if (c.isSpace() && !quoted) {
            if (have)
                out << Word{cur, start};
            cur.clear();
            have = false;
        } else {
            cur += c;
            have = true;
        }
    }
    *open = have;
    if (have)
        out << Word{cur, start};
    return out;
}

bool fits(const Candidate &c, const QString &typed) {
    if (typed.isEmpty())
        return true;
    const QStringList p = RcpLine::split(c.insert);
    const QString value = p.isEmpty() ? QString() : p.first();
    // a lane by its name, too
    return value.startsWith(typed, Qt::CaseInsensitive) || (c.insert.contains('-') && c.hint.startsWith(typed, Qt::CaseInsensitive));
}

} // namespace

RcpCompleter::RcpCompleter(RcpClient *client, QObject *parent) : QObject(parent), m_client(client) {}

QPair<QString, int> RcpCompleter::apply(const QString &line, int cursor, int start, const QString &insert) {
    const QString before = line.left(start) + insert + ' ';
    QString after = line.mid(cursor);
    if (after.startsWith(' '))
        after.remove(0, 1);
    return {before + after, int(before.size())};
}

RcpCompleter::Result RcpCompleter::complete(const QString &line, int cursor, const Sources &s) {
    cursor = qBound(0, cursor, int(line.size()));
    Result r{line, cursor, {}, cursor};
    bool open = false;
    QList<Word> w = words(line.left(cursor), &open);
    QString typed;
    if (open) {
        typed = w.last().value;
        r.start = w.last().start;
        w.removeLast();
    }
    QStringList done;
    for (const Word &x : w)
        done << x.value;
    // REQ id first: complete what comes after it
    if (!done.isEmpty() && is(done[0], "REQ")) {
        if (done.size() < 2)
            return r;
        done = done.mid(2);
    }
    Cands all;
    if (done.isEmpty()) {
        for (const auto &c : Commands)
            all << Candidate{c.first, c.second};
    } else {
        all = next(done[0], done.mid(1), s);
    }
    for (const Candidate &c : all)
        if (fits(c, typed))
            r.candidates << c;
    if (r.candidates.isEmpty())
        return r;
    if (r.candidates.size() == 1) {
        const auto [l, at] = apply(line, cursor, r.start, r.candidates.first().insert);
        r.line = l;
        r.cursor = at;
        return r;
    }
    // the candidates' common beginning, when it is longer than what is typed
    QString common = r.candidates.first().insert;
    for (const Candidate &c : r.candidates) {
        int k = 0;
        while (k < common.size() && k < c.insert.size() && common[k].toUpper() == c.insert[k].toUpper())
            ++k;
        common.truncate(k);
    }
    const QString typedRaw = line.mid(r.start, cursor - r.start);
    if (common.size() > typedRaw.size()) {
        r.line = line.left(r.start) + common + line.mid(cursor);
        r.cursor = r.start + int(common.size());
    }
    return r;
}

RcpCompleter::Sources RcpCompleter::sources() const {
    Sources s;
    if (!m_client)
        return s;
    for (const RcpClient::Lane &l : m_client->lanes())
        s.lanes << qMakePair(l.address, l.name);
    s.channels = m_client->channels();
    s.clips = m_client->clips();
    s.events = m_client->matchEvents();
    s.sessions = m_client->sessions();
    return s;
}

static QVariantMap toMap(const RcpCompleter::Result &r) {
    QVariantList cands;
    for (const Candidate &c : r.candidates)
        cands << QVariantMap{{"insert", c.insert}, {"hint", c.hint}};
    return {{"line", r.line}, {"cursor", r.cursor}, {"start", r.start}, {"candidates", cands}};
}

QVariantMap RcpCompleter::completeLine(const QString &line, int cursor) const { return toMap(complete(line, cursor, sources())); }

QVariantMap RcpCompleter::applyCandidate(const QString &line, int cursor, int start, const QString &insert) const {
    const auto [l, at] = apply(line, cursor, start, insert);
    return {{"line", l}, {"cursor", at}};
}
