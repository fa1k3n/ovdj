#include "ovcpcompleter.h"
#include "ovcpclient.h"
#include "ovcpline.h"

#include <QHash>
#include <QVariantList>
#include <algorithm>

using Candidate = OvcpCompleter::Candidate;
using Cands = QList<Candidate>;

namespace {

/// Commands and their parameters, for the hints.
const QList<QPair<QString, QString>> Commands = {
    {"LOADBG", "lane clip [SEEK ms] [LENGTH ms] [AUTO] [MIX ms [PAST a b]] [DELAY ms] [FADE ms] [AT n] [REPLACE]"}, {"PLAY", "lane [clip] [SEEK ms] [MIX ms [SMOOTH|LINEAR|CUT]] [PREVIEW] | lane THEN [lane MIX ms|BEAT n] | PFL clip [SEEK ms] [LENGTH ms] [LANE lane]"},
    {"PAUSE", "lane"}, {"RESUME", "lane"}, {"STOP", "lane [MIX ms [SMOOTH|LINEAR|CUT]]"}, {"CLEAR", "lane [n]"}, {"MOVE", "lane from to [COUNT n] [TO lane]"},
    {"MIXER", "channel|lane|MASTER|PFL DUCK|VOLUME|MASTERVOLUME|MUTE|CURVE|LOUDNESS|PFL|BLEND …"},
    {"START", "lane clip [ms]"}, {"ENDPOINT", "lane clip [ms|NONE]"}, {"GAIN", "clip [dB|NONE]"}, {"LEVELS", "clip [ms dB …|NONE]"}, {"SPONSOR", "clip [name|NONE]"}, {"SHUFFLE", "lane"}, {"CUE", "lane n"}, {"LANE", "LIST|ADD|REMOVE|MOVE|SET"}, {"MESSAGES", "IDS|TEXT"}, {"SESSION", "INFO|LIST|SAVE|LOAD|NEW|RESTART|DELETE"},
    {"MATCH", "INFO|SET|FORMAT|GAME|GAMETIME|MATCHDATA|OVR|LOG|ROSTER|READ|UNREAD|GAMES"}, {"CLS", "[prefix]"}, {"MEDIA", "LIST|BEATS clip|EXPORT venue"}, {"VENUE", "LIST|IMPORT json|USE name|NONE|REMOVE name"}, {"CINF", "clip"}, {"WAVEFORM", "clip"}, {"THUMBNAIL", "RETRIEVE clip"}, {"CALL", "lane SEEK ms"},
    {"INFO", "[channel|lane]"}, {"SUBSCRIBE", "[STATE] [TIME] [MATCH] [SPECTRUM] [HEALTH]"}, {"UNSUBSCRIBE", "[topic …]"}, {"PING", "[token]"},
    {"STREAMING", "[SPOTIFY [LOGIN|CODE url|LOGOUT|APP id|KEEP ON|OFF] | LINK url | FIND clip | MATCH clip url|NONE]"}, {"VERSION", ""}, {"HELLO", "0.1 name"}, {"BYE", ""},
    {"AUTOMATION", "[SCRIPTS | SCRIPT id | LIST | ADD script [NAME x] [ON|OFF] [PARAMS json] | SET n … | REMOVE n | RUN n | LOG [n]]"},
    {"REQ", "id command"},
};

Cands words(const QStringList &w) {
    Cands c;
    for (const QString &x : w)
        c << Candidate{x, {}};
    return c;
}

bool is(const QString &a, const char *b) { return a.compare(QLatin1String(b), Qt::CaseInsensitive) == 0; }

Cands lanes(const OvcpCompleter::Sources &s) {
    Cands c;
    for (const auto &l : s.lanes)
        c << Candidate{l.first, l.second};
    return c;
}

Cands addrs(const OvcpCompleter::Sources &s) { return words(s.channels) + lanes(s); }

Cands phones(const OvcpCompleter::Sources &s) { return s.pfl ? words({"PFL"}) : Cands(); }

Cands quoted(const QStringList &values) {
    Cands c;
    for (const QString &v : values)
        c << Candidate{OvcpLine::quote(v), {}};
    return c;
}

/// Where a clip goes: the files (CLS), then the streaming tracks the server knows (#42), by title. Either is found
/// by its title or artist too; a track shows as "title – artist" and inserts its clip id.
Cands clips(const OvcpCompleter::Sources &s) {
    QHash<QString, const OvcpCompleter::Sources::Track *> known;
    for (const auto &t : s.tracks)
        known.insert(t.clip, &t);
    const auto findBy = [](const OvcpCompleter::Sources::Track &t) { return t.artist.isEmpty() ? t.title : t.title + ' ' + t.artist; };
    Cands c;
    for (const QString &clip : s.clips) {
        Candidate x{OvcpLine::quote(clip), {}};
        if (const auto *t = known.value(clip)) {
            x.hint = t->title;
            x.words = findBy(*t);
        }
        c << x;
    }
    for (const auto &t : s.tracks)
        if (!s.clips.contains(t.clip))
            c << Candidate{OvcpLine::quote(t.clip), t.clip, t.artist.isEmpty() ? t.title : t.title + " – " + t.artist, findBy(t)};
    return c;
}

/// The keywords that may come next among `opts` (each with one number after it), given the parameters so far.
Cands options(const QStringList &done, const QStringList &opts) {
    if (!done.isEmpty() && opts.contains(done.last().toUpper()))
        return {}; // a number comes next
    return words(opts);
}

/// A lane's settings after LANE ADD's name or LANE SET's lane: keyword and value pairs, each keyword once.
Cands laneSettings(QStringList done, QStringList keys, const OvcpCompleter::Sources &s) {
    // the shape after MIX ms (#91) stands alone
    done.removeIf([](const QString &w) { return is(w, "SMOOTH") || is(w, "LINEAR") || is(w, "CUT"); });
    // THEN lane MIX ms | BEAT [n] | OFF, and WITH lane… | OFF (#220), are no pairs: they are taken out first
    for (const char *k : {"THEN", "WITH"}) {
        const auto word = std::find_if(done.begin(), done.end(), [&](const QString &w) { return is(w, k); });
        if (word == done.end())
            continue;
        const qsizetype at = word - done.begin();
        keys.removeAll(QLatin1String(k));
        qsizetype end = at + 1;
        const auto lane = [&](qsizetype i) { return done.value(i).contains('-'); };
        if (end == done.size())
            return lanes(s) + words({"OFF"});
        if (is(done[end], "OFF"))
            ++end;
        else if (is(k, "THEN")) {
            if (++end == done.size())
                return words({"MIX", "BEAT"});
            const bool beat = is(done[end++], "BEAT");
            if (!beat && end == done.size())
                return {}; // a number
            bool number = false;
            (void)done.value(end).toInt(&number);
            end += number;
        } else {
            while (lane(end))
                ++end;
            if (end == done.size()) { // more lanes, or another setting
                Cands out;
                for (const Candidate &l : lanes(s))
                    if (!done.mid(at).contains(l.insert))
                        out << l;
                done.remove(at, end - at);
                return out + laneSettings(done, keys, s);
            }
        }
        done.remove(at, end - at);
    }
    // MIX ms | BEAT [n] [MIX ms] (#529): the same
    for (qsizetype at = 0; at + 1 < done.size(); ++at) {
        if (!is(done[at], "MIX") || !is(done[at + 1], "BEAT"))
            continue;
        bool number = false;
        (void)done.value(at + 2).toInt(&number);
        done.remove(at + 1, number ? 2 : 1);
        if (done.size() == at + 1) { // the crossfade that stands in for it, or another setting
            done.removeLast();
            return laneSettings(done, keys, s);
        }
        if (is(done[at + 1], "MIX"))
            done.remove(at, 1);
        else
            done.insert(at + 1, "0");
        break;
    }
    if (done.size() % 2 == 1 && is(done.last(), "MIX"))
        return words({"BEAT"}); // or a number
    if (done.size() % 2 == 1)
        return is(done.last(), "RESUME") || is(done.last(), "AUTO") || is(done.last(), "LOOP") || is(done.last(), "SHUFFLE") || is(done.last(), "HOLD") ? words({"ON", "OFF"}) : Cands(); // a value comes next
    Cands out;
    for (const QString &k : keys)
        if (!done.contains(k, Qt::CaseInsensitive))
            out << Candidate{k, {}};
    return out;
}

/// The candidates for parameter number `a.size()` of a command, `a` being the parameters before it.
Cands next(const QString &cmd, const QStringList &a, const OvcpCompleter::Sources &s) {
    const qsizetype n = a.size();
    const QString c = cmd.toUpper();
    if (c == "START")
        return n == 0 ? lanes(s) : n == 1 ? clips(s) : Cands();
    // an end point is a number, or NONE (to the end)
    if (c == "ENDPOINT")
        return n == 0 ? lanes(s) : n == 1 ? clips(s) : n == 2 ? words({"NONE"}) : Cands();
    if (c == "LOADBG") {
        if (n < 2)
            return n == 0 ? lanes(s) : clips(s);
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
            return lanes(s) + phones(s);
        if (is(a[0], "PFL")) { // the headphones' own player (#215)
            if (n == 1)
                return clips(s);
            return is(a.last(), "LANE") ? lanes(s) : options(a.mid(2), {"SEEK", "LENGTH", "LANE"});
        }
        if (n == 1)
            return clips(s) + words({"SEEK", "MIX", "THEN"});
        if (is(a[1], "THEN")) // over to the lane it is set to go to (#220)
            return {};
        // SEEK and MIX take a number; PREVIEW stands alone, after a clip (heard without changing the lane, #77).
        QStringList done = a.mid(1);
        const bool clip = !QStringList({"SEEK", "MIX"}).contains(a.value(1).toUpper()), preview = clip && !done.contains("PREVIEW", Qt::CaseInsensitive);
        done.removeIf([](const QString &w) { return is(w, "PREVIEW"); });
        if (!done.isEmpty() && QStringList({"SEEK", "MIX"}).contains(done.last().toUpper()))
            return {};
        return options(done, {"SEEK", "MIX"}) + (preview ? words({"PREVIEW"}) : Cands());
    }
    // Playback commands take one lane, as in CasparCG; CLEAR lane n takes entry n off the lane (a number).
    if (c == "PAUSE" || c == "RESUME" || c == "CLEAR" || c == "MOVE" || c == "SHUFFLE" || c == "CUE")
        return n == 0 ? lanes(s) : Cands();
    if (c == "STOP")
        return n == 0 ? lanes(s) : options(a.mid(1), {"MIX"});
    if (c == "INFO")
        return n == 0 ? addrs(s) : Cands();
    // CLS takes a folder: the files only
    if (c == "CLS")
        return n == 0 ? quoted(s.clips) : Cands();
    if (c == "CINF" || c == "WAVEFORM")
        return n == 0 ? clips(s) : Cands();
    if (c == "HELLO")
        return n == 0 ? words({OvcpClient::Protocol}) : Cands();
    if (c == "SUBSCRIBE") {
        Cands out;
        for (const QString &t : {QString("STATE"), QString("TIME"), QString("MATCH"), QString("SPECTRUM"), QString("HEALTH")})
            if (!a.contains(t, Qt::CaseInsensitive))
                out << Candidate{t, {}};
        return out;
    }
    if (c == "MIXER") {
        if (n == 0)
            return addrs(s) + words({"MASTER"}) + phones(s);
        if (n == 1 && is(a[0], "MASTER"))
            return words({"VOLUME"});
        if (n == 1)
            return is(a[0], "PFL") ? words({"BLEND", "MASTERVOLUME", "OUTPUT", "TEST"}) : a[0].contains('-') ? words({"VOLUME", "PFL"}) : words({"DUCK", "MASTERVOLUME", "MUTE", "CURVE", "LOUDNESS"}) + phones(s);
        if (n == 2 && is(a[1], "MUTE"))
            return words({"ON", "OFF"});
        if (n == 2 && is(a[1], "PFL"))
            return words({"ON", "OFF"});
        if (n == 2 && is(a[1], "CURVE"))
            return words({"LINEAR", "SQUARE", "LOG"});
        if (n == 2 && is(a[1], "LOUDNESS"))
            return words({"OFF", "-18", "-14"});
        return {};
    }
    if (c == "LANE") {
        if (n == 0)
            return words({"LIST", "ADD", "REMOVE", "MOVE", "SET"});
        const QString sub = a[0].toUpper();
        if (sub == "LIST")
            return n == 1 ? words(s.channels) : Cands();
        if (sub == "REMOVE" || sub == "MOVE") // to an address that is free
            return n == 1 ? lanes(s) : Cands();
        if (sub == "ADD")
            return n < 3 ? Cands() : laneSettings(a.mid(3), {"RESUME", "AUTO", "MIX", "LOOP", "SHUFFLE", "HOLD", "THEN", "WITH"}, s);
        if (sub == "SET")
            return n == 1 ? lanes(s) : laneSettings(a.mid(2), {"NAME", "RESUME", "AUTO", "MIX", "LOOP", "SHUFFLE", "HOLD", "THEN", "WITH"}, s);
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
    if (c == "AUTOMATION")
        return n == 0 ? words({"SCRIPTS", "SCRIPT", "LIST", "ADD", "SET", "REMOVE", "LOG"}) : Cands();
    if (c == "VENUE")
        return n == 0 ? words({"LIST", "IMPORT", "USE", "REMOVE"}) : Cands();
    if (c == "MEDIA")
        return n == 0 ? words({"LIST", "EXPORT"}) : Cands();
    if (c == "STREAMING") {
        // The service, then what to ask it; only Spotify is built (#39).
        if (n == 0)
            return words({"SPOTIFY", "LINK", "FIND", "MATCH"});
        if (n == 1 && is(a[0], "SPOTIFY"))
            return words({"LOGIN", "CODE", "LOGOUT", "APP", "KEEP"});
        if (n == 2 && is(a[1], "KEEP"))
            return words({"ON", "OFF"});
        return {};
    }
    if (c == "MATCH") {
        if (n == 0)
            return words({"INFO", "SET", "FORMAT", "GAME", "GAMETIME", "MATCHDATA", "OVR", "LOG", "ROSTER", "READ", "UNREAD", "GAMES"});
        const QString sub = a[0].toUpper();
        if ((sub == "READ" || sub == "UNREAD") && n == 1) {
            Cands out;
            for (const auto &e : s.events)
                out << Candidate{e.first, e.second};
            return out;
        }
        if (sub == "GAME" && n == 1)
            return words({"OFF"});
        if (sub == "FORMAT" && n == 1)
            return words({"USE", "SAVE", "REMOVE"});
        if (sub == "GAMETIME" && n == 1)
            return words({"OVR", "PROFIXIO", "GENIUS", "GPIO", "OFF"});
        if (sub == "MATCHDATA" && n == 1)
            return words({"OVR", "PROFIXIO", "GENIUS", "OFF"});
        if (sub == "OVR" && n == 1)
            return words({"ON", "OFF"});
        if (sub == "SET") {
            // keyword, value (SCORE has two)
            qsizetype i = 1;
            while (i < n) {
                const qsizetype take = is(a[i], "SCORE") ? 3 : 2;
                if (i + take > n)
                    return is(a[i], "RUN") ? words({"ON", "OFF"}) : Cands(); // a value comes next
                i += take;
            }
            return words({"SCORE", "HOME", "AWAY", "PERIOD", "CLOCK", "RUN"});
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
    const QStringList p = OvcpLine::split(c.insert);
    const QString value = p.isEmpty() ? QString() : p.first();
    if (value.startsWith(typed, Qt::CaseInsensitive))
        return true;
    // a clip by its title or artist: what is typed begins one of their words
    for (qsizetype i = 0; i < c.words.size(); ++i)
        if ((i == 0 || !c.words[i - 1].isLetterOrNumber()) && c.words.mid(i).startsWith(typed, Qt::CaseInsensitive))
            return true;
    // a lane by its name, too
    return c.words.isEmpty() && c.label.isEmpty() && c.insert.contains('-') && c.hint.startsWith(typed, Qt::CaseInsensitive);
}

} // namespace

OvcpCompleter::OvcpCompleter(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {}

QPair<QString, int> OvcpCompleter::apply(const QString &line, int cursor, int start, const QString &insert) {
    const QString before = line.left(start) + insert + ' ';
    QString after = line.mid(cursor);
    if (after.startsWith(' '))
        after.remove(0, 1);
    return {before + after, int(before.size())};
}

OvcpCompleter::Result OvcpCompleter::complete(const QString &line, int cursor, const Sources &s) {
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
    // only when it goes on from what is typed: tracks found by title share "spotify:track:", which is no help
    if (common.size() > typedRaw.size() && common.startsWith(typedRaw, Qt::CaseInsensitive)) {
        r.line = line.left(r.start) + common + line.mid(cursor);
        r.cursor = r.start + int(common.size());
    }
    return r;
}

OvcpCompleter::Sources OvcpCompleter::sources() const {
    Sources s;
    if (!m_client)
        return s;
    for (const OvcpClient::Lane &l : m_client->lanes())
        s.lanes << qMakePair(l.address, l.name);
    s.channels = m_client->channels();
    s.pfl = m_client->hasPfl();
    s.clips = m_client->clips();
    s.events = m_client->matchEvents();
    s.sessions = m_client->sessions();
    for (const OvcpClient::Track &t : m_client->tracks())
        s.tracks << Sources::Track{t.clip, t.title, t.artist};
    return s;
}

static QVariantMap toMap(const OvcpCompleter::Result &r) {
    QVariantList cands;
    for (const Candidate &c : r.candidates)
        cands << QVariantMap{{"insert", c.insert}, {"hint", c.hint}, {"label", c.label}};
    return {{"line", r.line}, {"cursor", r.cursor}, {"start", r.start}, {"candidates", cands}};
}

QVariantMap OvcpCompleter::completeLine(const QString &line, int cursor) const { return toMap(complete(line, cursor, sources())); }

QVariantMap OvcpCompleter::applyCandidate(const QString &line, int cursor, int start, const QString &insert) const {
    const auto [l, at] = apply(line, cursor, start, insert);
    return {{"line", l}, {"cursor", at}};
}
