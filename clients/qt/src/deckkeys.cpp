#include "deckkeys.h"

#include "rcprules.h"

#include <QJsonArray>
#include <QRegularExpression>
#include <algorithm>
#include <cmath>

namespace Deck {

QJsonObject Face::json() const {
    return {{"label", label}, {"sub", sub}, {"big", big}, {"icon", icon}, {"color", color},
            {"lit", lit}, {"gray", gray}, {"hold", hold}, {"press", press}};
}

std::optional<QString> color(const QString &s) {
    static const QRegularExpression re("^#[0-9a-fA-F]{6}$");
    const QString t = s.trimmed();
    if (!re.match(t).hasMatch())
        return std::nullopt;
    return t.toLower();
}

bool pathData(const QString &s) {
    if (s.size() < 2 || s.size() > 2000 || !(s.startsWith('M') || s.startsWith('m')))
        return false;
    static const QString allowed = "MmLlHhVvCcSsQqTtAaZz0123456789.,+-eE ";
    return std::all_of(s.begin(), s.end(), [](QChar c) { return allowed.contains(c); });
}

std::optional<QString> icon(const QString &s) {
    const QString t = s.trimmed();
    if (Icons.contains(t) || pathData(t))
        return t;
    return std::nullopt;
}

QString mmss(double seconds) {
    const qint64 s = qint64(std::ceil(std::max(0.0, seconds)));
    return QString("%1:%2").arg(s / 60).arg(s % 60, 2, 10, QChar('0'));
}

// ---------- the state ----------

LaneState Lane::state() const {
    if (foreground)
        return foreground->paused ? LaneState::Paused : LaneState::Playing;
    if (suspended)
        return LaneState::Covered;
    if (cue || !waiting.isEmpty())
        return LaneState::Cued;
    return LaneState::Empty;
}

QString Lane::clip() const {
    if (foreground)
        return foreground->clip;
    if (suspended)
        return suspended->clip;
    if (cue)
        return cue->first;
    return waiting.value(0);
}

QString Lane::presetClip() const { return RcpRules::presetClip(json); }

static std::optional<Song> song(const QJsonValue &v) {
    if (!v.isObject())
        return std::nullopt;
    const QJsonObject o = v.toObject();
    if (!o.value("clip").isString())
        return std::nullopt;
    return Song{o.value("clip").toString(), o.value("position").toInteger(), o.value("length").toInteger(), o.value("paused").toBool()};
}

static QStringList clips(const QJsonValue &v) {
    QStringList out;
    for (const QJsonValue &e : v.toArray())
        if (e.toObject().value("clip").isString())
            out << e.toObject().value("clip").toString();
    return out;
}

static QString teamCode(const QJsonValue &v) {
    if (v.isObject()) {
        const QJsonObject o = v.toObject();
        return o.value(o.contains("code") ? "code" : "name").toString();
    }
    return v.toString();
}

static Match matchOf(const QJsonObject &m) {
    Match g;
    const QJsonValue score = m.value("score");
    if (score.isObject()) {
        g.home = score.toObject().value("home").toInt();
        g.away = score.toObject().value("away").toInt();
    } else if (score.isArray()) {
        g.home = score.toArray().at(0).toInt();
        g.away = score.toArray().at(1).toInt();
    }
    const QJsonValue period = m.value("period");
    if (period.isDouble())
        g.period = period.toInt();
    else if (period.toString() == "OT")
        g.period = 4;
    g.clock = m.value("clock").toString();
    g.homeCode = teamCode(m.value("home"));
    g.awayCode = teamCode(m.value("away"));
    // OVR feeds the game time (#191); from a server that does not say: OVR's link, `connected`, or the match's `ovr` flag
    // (or the OVR connection's own `connected`)
    if (m.value("gametime").isObject())
        g.ovr = m.value("gametime").toObject().value("adapter").toString() == "ovr";
    else if (m.value("connected").isBool())
        g.ovr = m.value("connected").toBool();
    else if (m.value("ovr").isBool())
        g.ovr = m.value("ovr").toBool();
    else
        g.ovr = m.value("ovr").toObject().value("connected").toBool();
    return g;
}

QString State::title(const QString &clip) const {
    const QString t = titles.value(clip);
    return t.isEmpty() ? RcpRules::title(clip) : t;
}

State State::from(const QJsonObject &channels, const QJsonObject &match, const QJsonObject &session) {
    State st;
    st.channels = channels;
    for (auto c = channels.begin(); c != channels.end(); ++c) {
        bool ok = false;
        const int ch = c.key().toInt(&ok);
        if (!ok)
            continue;
        const QJsonObject chan = c->toObject();
        st.duck.insert(ch, chan.value("duck").toDouble(1.0));
        const QJsonObject layers = chan.value("layers").toObject();
        for (auto l = layers.begin(); l != layers.end(); ++l) {
            const int layer = l.key().toInt(&ok);
            if (!ok)
                continue;
            const QJsonObject o = l->toObject();
            Lane x;
            x.ch = ch;
            x.layer = layer;
            x.json = o;
            x.name = o.value("name").toString();
            x.foreground = song(o.value("foreground"));
            x.suspended = song(o.value("suspended"));
            const QJsonObject bg = o.value("background").toObject();
            if (bg.value("clip").isString())
                x.cue = qMakePair(bg.value("clip").toString(), bg.value("length").toInteger());
            x.waiting = clips(o.value("waiting"));
            x.played = clips(o.value("played"));
            x.color = Deck::color(o.value("color").toString());
            x.icon = Deck::icon(o.value("icon").toString());
            x.pad = o.value("pad").toBool();
            st.lanes << x;
        }
    }
    st.game = matchOf(match);
    st.session = session;
    st.position = [lanes = st.lanes](const QString &addr) -> qint64 {
        for (const Lane &l : lanes)
            if (l.addr() == addr)
                return l.foreground ? l.foreground->position : l.suspended ? l.suspended->position : 0;
        return 0;
    };
    return st;
}

QList<const Lane *> State::sorted() const {
    QList<const Lane *> v;
    for (const Lane &l : lanes)
        v << &l;
    std::sort(v.begin(), v.end(), [](const Lane *a, const Lane *b) { return a->ch != b->ch ? a->ch < b->ch : a->layer > b->layer; });
    return v;
}

const Lane *State::lane(const QString &addr) const {
    for (const Lane &l : lanes)
        if (l.addr() == addr)
            return &l;
    return nullptr;
}

bool State::ducked() const {
    return std::any_of(duck.begin(), duck.end(), [](double d) { return d < 0.999; });
}

std::optional<qint64> State::left(const QString &addr) const {
    const Lane *l = lane(addr);
    if (!l)
        return std::nullopt;
    if (mixLeft)
        return mixLeft(addr);
    const std::optional<Song> &s = l->foreground ? l->foreground : l->suspended;
    if (!s || s->length <= 0)
        return std::nullopt;
    return std::max<qint64>(0, s->length - (position ? position(addr) : s->position));
}

// ---------- the keys ----------

const QList<Model> &models() {
    static const QList<Model> all{{"xl", "Stream Deck XL", 8, 4, 96},
                                  {"mk2", "Stream Deck (15 keys)", 5, 3, 72},
                                  {"neo", "Stream Deck Neo", 4, 2, 96},
                                  {"mini", "Stream Deck Mini", 3, 2, 80},
                                  {"pedal", "Stream Deck Pedal", 3, 1, 0}};
    return all;
}

const Model &model(const QString &id) {
    for (const Model &m : models())
        if (m.id == id)
            return m;
    return models().first();
}

QString fnName(const QString &fn) {
    static const QHash<QString, QString> names{
        {"", "Nothing"},         {"pad", "Shortcut"},           {"sfx", "Sound-effect shortcut"}, {"stop-music", "Stop music"},
        {"stop-now", "Stop now"}, {"pause", "Pause"},        {"announce", "Announce"},     {"now-lane", "Now playing"},
        {"now-title", "Title"},   {"now-left", "Time left"}, {"home-up", "Home +1"},       {"home-down", "Home −1"},
        {"score", "Score"},       {"away-up", "Away +1"},    {"away-down", "Away −1"},     {"clock", "Clock"},
        {"period", "Period"},     {"new-game", "New game"}};
    return names.value(fn, fn);
}

QStringList standard(const QString &id) {
    const QStringList pad8(8, "pad"), sfx8(8, "sfx");
    if (id == "mk2")
        return QStringList(5, "pad") + QStringList{"stop-music", "pause", "announce", "now-left", "stop-now"} + QStringList(5, "sfx");
    if (id == "neo")
        return QStringList(4, "pad") + QStringList{"stop-music", "announce", "now-left", "stop-now"};
    if (id == "mini")
        return QStringList(3, "pad") + QStringList{"stop-music", "announce", "stop-now"};
    if (id == "pedal")
        return {"pause", "announce", "stop-music"};
    return pad8 + QStringList{"stop-music", "pause", "announce", "now-lane", "now-title", "now-left", "", "stop-now"} +
           QStringList{"home-up", "home-down", "score", "away-up", "away-down", "clock", "period", "new-game"} + sfx8;
}

QStringList layout(const QString &id, const QStringList &saved) {
    const bool good = saved.size() == model(id).keys() && std::all_of(saved.begin(), saved.end(), [](const QString &f) { return Fns.contains(f); });
    return good ? saved : standard(id);
}

QStringList View::layout() const { return keys.isEmpty() ? standard("xl") : keys; }

QStringList pads(const State &st, const QStringList &layoutIn) {
    const QStringList layout = layoutIn.isEmpty() ? standard("xl") : layoutIn;
    QStringList k(layout.size());
    QList<int> order, more;
    for (int i = 0; i < layout.size(); ++i) {
        if (layout[i] == "pad")
            order << i;
        else if (layout[i] == "sfx")
            more << i;
    }
    QList<const Lane *> all;
    if (st.shown) {
        for (const QString &addr : *st.shown)
            if (const Lane *l = st.lane(addr))
                all << l;
    } else {
        all = st.sorted();
    }
    // the lane pads on the pad keys, then on the sound-effect keys; then the sound-effect pads
    QList<int> keys = order + more;
    int next = 0;
    for (const Lane *l : all) {
        if (l->pad)
            continue;
        if (next == keys.size())
            return k;
        k[keys[next++]] = l->addr();
    }
    QList<const Lane *> presets;
    for (const Lane *l : all)
        if (l->pad)
            presets << l;
    if (!st.shown)
        std::sort(presets.begin(), presets.end(), [](const Lane *a, const Lane *b) { return a->ch != b->ch ? a->ch < b->ch : a->layer < b->layer; });
    // never on a pad key: those are the lanes'
    int at = std::max(0, int(next - order.size()));
    for (const Lane *l : presets) {
        if (at >= more.size())
            break;
        k[more[at++]] = l->addr();
    }
    return k;
}

QString padCommand(const Lane &l) {
    if (l.pad)
        return RcpRules::presetCommand(l.json, l.addr());
    switch (l.state()) {
    case LaneState::Playing:
        return "STOP " + l.addr() + " MIX 800";
    case LaneState::Empty:
        return {};
    default:
        return "PLAY " + l.addr();
    }
}

QStringList stoppable(const State &st) { return RcpRules::stoppableLanes(st.channels); }

const Lane *top(const State &st) {
    const QList<const Lane *> all = st.sorted();
    for (const Lane *l : all)
        if (l->foreground && !l->foreground->paused)
            return l;
    for (const Lane *l : all)
        if (l->foreground)
            return l;
    return nullptr;
}

std::optional<Action> action(const View &v, int key) {
    const QStringList layout = v.layout();
    if (!v.connected || key < 0 || key >= layout.size())
        return std::nullopt;
    const State &st = *v.state;
    auto now = [](const QStringList &c) -> std::optional<Action> {
        if (c.isEmpty())
            return std::nullopt;
        return Action{false, c};
    };
    if (const QString addr = pads(st, layout).value(key); !addr.isEmpty()) {
        const Lane *l = st.lane(addr);
        const QString c = l ? padCommand(*l) : QString();
        return c.isEmpty() ? std::nullopt : std::optional<Action>(Action{false, {c}});
    }
    const Match &g = st.game;
    auto score = [&](const char *side, int n) -> std::optional<Action> {
        if (n < 0)
            return std::nullopt;
        return Action{true, {QString("MATCH SET %1 %2").arg(side).arg(n)}};
    };
    const QString fn = layout[key];
    if (fn == "stop-music")
        return now(RcpRules::stopCommands(st.channels));
    if (fn == "stop-now")
        return now(RcpRules::stopNowCommands(st.channels));
    if (fn == "pause") {
        if (const Lane *l = top(st))
            return Action{false, {QString("%1 %2").arg(l->foreground->paused ? "RESUME" : "PAUSE", l->addr())}};
        return std::nullopt;
    }
    if (fn == "announce")
        return now(RcpRules::announceCommands(st.channels, std::clamp(v.announce, 0, 100)));
    if (fn == "home-up")
        return score("HOME", g.home + 1);
    if (fn == "home-down")
        return score("HOME", g.home - 1);
    if (fn == "away-up")
        return score("AWAY", g.away + 1);
    if (fn == "away-down")
        return score("AWAY", g.away - 1);
    if (fn == "period") {
        if (g.period >= 4)
            return std::nullopt;
        return Action{false, {QString("MATCH SET PERIOD %1").arg(g.period + 1)}};
    }
    if (fn == "new-game")
        return Action{true, {"SESSION RESTART"}};
    return std::nullopt;
}

QPair<QString, QString> laneLook(const QString &name) {
    const QString n = name.toLower();
    auto has = [&](std::initializer_list<const char *> ws) {
        return std::any_of(ws.begin(), ws.end(), [&](const char *w) { return n.contains(QString::fromUtf8(w)); });
    };
    if (has({"away"}))
        return {"goal", "away"};
    if (has({"goal", "mål"}))
        return {"goal", "home"};
    if (has({"pause", "break", "paus"}))
        return {"pause", "pause"};
    if (has({"penalt", "utvisning"}))
        return {"whistle", "pen"};
    if (has({"power"}))
        return {"pp", "warn"};
    if (has({"crowd", "sfx", "publik"}))
        return {"puck", "warm"};
    if (has({"interm", "warm", "period"}))
        return {"zamboni", "ok"};
    return {"play", "acc"};
}

QPair<QString, QString> presetLook(const QString &name) {
    const QString n = name.toLower();
    auto has = [&](std::initializer_list<const char *> ws) {
        return std::any_of(ws.begin(), ws.end(), [&](const char *w) { return n.contains(QString::fromUtf8(w)); });
    };
    if (has({"air"}))
        return {"play", "warn"};
    if (has({"horn"}))
        return {"play", "home"};
    if (has({"drum", "clap", "trum"}))
        return {"play", "acc"};
    if (has({"cheer", "chant", "crowd", "fans"}))
        return {"puck", "warm"};
    if (has({"whistle", "vissl", "buzz", "bell", "klock"}))
        return {"whistle", "pen"};
    if (has({"siren"}))
        return {"auto", "ok"};
    return {"play", "pause"};
}

QPair<QString, QString> look(const Lane &l) {
    const auto [i, c] = l.pad ? presetLook(l.name) : laneLook(l.name);
    return {l.icon.value_or(i), l.color.value_or(c)};
}

static Face face(const QString &label, const QString &icon, const QString &color) {
    Face f;
    f.label = label;
    f.icon = icon;
    f.color = color;
    f.press = true;
    return f;
}

static QString leftText(const State &st, const QString &addr) {
    const std::optional<qint64> left = st.left(addr);
    return left ? mmss(*left / 1000.0) : QString();
}

static Face padFace(const State &st, const Lane &l) {
    const auto [icon, color] = look(l);
    const QString left = leftText(st, l.addr());
    if (l.pad) {
        Face f = face(l.name.isEmpty() ? "Sound" : l.name, icon, color);
        const bool on = l.foreground && !l.foreground->paused;
        const QString clip = l.presetClip();
        f.lit = on;
        if (on)
            f.sub = left.isEmpty() ? "Playing" : left + " left";
        else if (!clip.isEmpty())
            f.sub = l.cue && l.cue->second > 0 ? mmss(l.cue->second / 1000.0) : QString();
        else
            f.sub = "No sound set";
        f.gray = !on && clip.isEmpty();
        return f;
    }
    Face f = face(l.name.isEmpty() ? "Shortcut" : l.name, icon, color);
    switch (l.state()) {
    case LaneState::Playing:
        f.sub = left.isEmpty() ? "Playing" : left + " left";
        break;
    case LaneState::Paused:
        f.sub = "Paused";
        break;
    case LaneState::Covered:
        f.sub = "Covered";
        break;
    case LaneState::Cued:
        f.sub = "Cued · " + st.title(l.clip());
        break;
    case LaneState::Empty:
        f.sub = "Nothing cued";
        break;
    }
    f.lit = l.state() == LaneState::Playing;
    f.gray = l.state() == LaneState::Empty;
    return f;
}

/// The game clock within its period (the total time is given).
static QString periodClock(const QString &total, int period) {
    const int c = RcpRules::seconds(total.trimmed());
    if (c < 0)
        return {};
    const int start = period >= 4 ? 3600 : std::max(0, period - 1) * 1200;
    return mmss(c >= start ? c - start : c);
}

QList<Face> faces(const View &v) {
    const State &st = *v.state;
    const QStringList layout = v.layout();
    // the faces of the functions, by name, as on the XL's standard keys; then each key takes its function's
    QList<Face> k(Keys);

    const bool idle = stoppable(st).isEmpty();
    k[StopMusic] = face("Stop music", "fade", "warn");
    k[StopMusic].sub = "Fade out";
    k[StopMusic].gray = idle;
    k[StopNow] = face("Stop now", "", "danger");
    k[StopNow].sub = "No fade";
    k[StopNow].gray = idle;
    const Lane *t = top(st);
    const bool paused = t && t->foreground && t->foreground->paused;
    if (paused) {
        k[Pause] = face("Resume", "play", "ok");
        k[Pause].lit = true;
    } else {
        k[Pause] = face("Pause", "pause", "acc");
    }
    k[Pause].gray = !t;
    // red while the music is down: it must not be left so
    k[Announce] = st.ducked() ? face("Announcing", "", "danger") : face("Announce", "", "blue");
    if (st.ducked()) {
        double level = 1.0;
        for (double d : st.duck)
            level = std::min(level, d);
        k[Announce].lit = true;
        k[Announce].sub = QString("Music at %1%").arg(qRound(level * 100));
    } else {
        k[Announce].sub = QString(v.announceHold ? "Hold · to %1%" : "Music to %1%").arg(v.announce);
    }

    // Now playing, over three keys.
    if (t && t->foreground) {
        const auto [icon, color] = look(*t);
        auto info = [&](const QString &label) {
            Face f;
            f.label = label;
            f.color = color;
            return f;
        };
        k[NowLane] = info(t->name);
        k[NowLane].icon = icon;
        k[NowLane].sub = t->foreground->paused ? "Paused" : "Now playing";
        k[NowTitle] = info(st.title(t->foreground->clip));
        k[NowTitle].sub = "Title";
        const QString left = leftText(st, t->addr());
        k[NowLeft] = info("");
        k[NowLeft].big = left.isEmpty() ? "–:––" : left;
        k[NowLeft].sub = "Left";
    } else {
        auto info = [](const QString &label) {
            Face f;
            f.label = label;
            f.color = "mute";
            f.gray = true;
            return f;
        };
        k[NowLane] = info("Now");
        k[NowLane].icon = "play";
        k[NowLane].sub = "Nothing plays";
        k[NowLeft] = info("");
        k[NowLeft].big = "–:––";
        k[NowLeft].sub = "Left";
    }

    // Score, clock, period, New game.
    const Match &g = st.game;
    const QString home = g.homeCode.isEmpty() ? "Home" : g.homeCode;
    const QString away = g.awayCode.isEmpty() ? "Away" : g.awayCode;
    auto team = [&](const QString &shortName, const QString &big, const QString &color, bool gray) {
        Face f = face(shortName, "", color);
        f.big = big;
        f.sub = "Hold 2 s";
        f.hold = !gray;
        f.press = !gray;
        f.gray = gray;
        return f;
    };
    k[HomeUp] = team(home, "+1", "home", false);
    k[HomeDown] = team(home, "−1", "home", g.home <= 0);
    k[AwayUp] = team(away, "+1", "away", false);
    k[AwayDown] = team(away, "−1", "away", g.away <= 0);
    k[Score] = Face{};
    k[Score].label = home + " · " + away;
    k[Score].big = QString("%1–%2").arg(g.home).arg(g.away);
    k[Score].color = "led";
    k[Clock] = Face{};
    k[Clock].label = "Clock";
    const QString clock = periodClock(g.clock, g.period);
    k[Clock].big = clock.isEmpty() ? "–:––" : clock;
    k[Clock].sub = g.ovr ? "From OVR" : QString();
    k[Clock].color = "blue";
    const bool next = g.period < 4;
    k[Period] = face("Period", "", "blue");
    k[Period].big = g.period == 0 ? "–" : g.period >= 4 ? "OT" : QString("P%1").arg(g.period);
    k[Period].sub = next ? "Next ›" : QString();
    k[Period].press = next;
    k[NewGame] = face("New game", "whistle", "danger");
    k[NewGame].sub = "Hold 2 s";
    k[NewGame].hold = true;

    if (!v.connected) {
        // Nothing acts without the server: every key gray, and the now-playing key says why.
        for (Face &f : k) {
            f.press = f.hold = f.lit = false;
            if (!f.blank())
                f.gray = true;
        }
        k[NowLane] = Face{};
        k[NowLane].label = "Puckspin";
        k[NowLane].sub = "Not connected";
        k[NowLane].color = "warn";
    }
    const QStringList xl = standard("xl");
    QList<Face> out(layout.size());
    const QStringList p = pads(st, layout);
    for (int key = 0; key < layout.size(); ++key) {
        if (const Lane *l = p[key].isEmpty() ? nullptr : st.lane(p[key])) {
            out[key] = padFace(st, *l);
            if (!v.connected) {
                out[key].press = out[key].hold = out[key].lit = false;
                out[key].gray = true;
            }
        } else if (const QString &fn = layout[key]; !fn.isEmpty() && fn != "pad" && fn != "sfx") {
            out[key] = k[xl.indexOf(fn)];
        }
    }
    return out;
}

} // namespace Deck
