#include "controller.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcprules.h"
#include "control.h"

#include <QDateTime>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QRegularExpression>
#include <QSaveFile>
#include <algorithm>
#include <cmath>

using namespace OvcpRules;

namespace {
/// The functions every layout has, in the order they are shown; the shortcuts ("pad:NAME") come after them.
struct Fn {
    const char *fn, *name;
};
const Fn Fixed[] = {
    {"a.play", QT_TRANSLATE_NOOP("Controller", "Play and stop")},
    {"a.pfl", QT_TRANSLATE_NOOP("Controller", "Listen first (PFL)")},
    {"a.level", QT_TRANSLATE_NOOP("Controller", "Level")},
    {"a.then", QT_TRANSLATE_NOOP("Controller", "Hand over")},
    {"a.load", QT_TRANSLATE_NOOP("Controller", "Add the song chosen in Media")},
    {"b.play", QT_TRANSLATE_NOOP("Controller", "Play and stop")},
    {"b.pfl", QT_TRANSLATE_NOOP("Controller", "Listen first (PFL)")},
    {"b.level", QT_TRANSLATE_NOOP("Controller", "Level")},
    {"b.then", QT_TRANSLATE_NOOP("Controller", "Hand over")},
    {"b.load", QT_TRANSLATE_NOOP("Controller", "Add the song chosen in Media")},
    {"ear.blend", QT_TRANSLATE_NOOP("Controller", "Arena or listen first")},
    {"ear.level", QT_TRANSLATE_NOOP("Controller", "Level")},
    {"browse", QT_TRANSLATE_NOOP("Controller", "Choose a song in Media")},
    {"stop", QT_TRANSLATE_NOOP("Controller", "Stop music")},
    {"stopnow", QT_TRANSLATE_NOOP("Controller", "Stop now")},
    {"announce", QT_TRANSLATE_NOOP("Controller", "Announce")},
};
bool known(const QString &fn) {
    static const QRegularExpression mixer("^(bus:[1-9][0-9]{0,3}\\.(fader|mute)|master\\.fader)$");
    return (fn.startsWith("pad:") && fn.size() > 4) || mixer.match(fn).hasMatch() || std::any_of(std::begin(Fixed), std::end(Fixed), [&](const Fn &f) { return fn == f.fn; });
}
qint64 nowMs() { return QDateTime::currentMSecsSinceEpoch(); }
}

Controller::Controller(OvcpClient *ovcp, OvcpGame *game, Control *settings, QObject *parent)
    : QObject(parent), m_ovcp(ovcp), m_game(game), m_settings(settings), m_factory([this] { return MidiDevice::make(m_settings->serial()); }), m_layout(layoutOf(settings->layout())),
      m_announce(game, settings) {
    connect(m_game, &OvcpGame::changed, this, &Controller::again);
    m_send.setSingleShot(true);
    m_send.setInterval(SendMs);
    m_send.setTimerType(Qt::PreciseTimer);
    connect(&m_send, &QTimer::timeout, this, &Controller::flush);
    // a song's end shows on the lights without an event of its own
    m_ticker.setInterval(200);
    connect(&m_ticker, &QTimer::timeout, this, &Controller::lights);
}

Controller::~Controller() { setEnabled(false); }

void Controller::setEnabled(bool on) {
    if (on == enabled())
        return;
    if (on) {
        m_device = m_factory();
        m_device->setParent(this);
        connect(m_device, &MidiDevice::message, this, &Controller::take);
        connect(m_device, &MidiDevice::connectedChanged, this, [this] {
            // pulled out with a button down: nothing is held any more
            if (!plugged())
                m_announce.press(false);
            m_down.clear();
            m_faders.clear();
            m_lit.clear();
            again();
        });
        m_ticker.start();
    } else {
        m_announce.press(false);
        for (auto it = m_lit.cbegin(); it != m_lit.cend(); ++it)
            if (const QStringList c = it.key().split(':'); it.value() && c.size() == 3)
                m_device->send((c[0] == "note" ? 0x90 : 0xb0) | c[1].toInt(), c[2].toInt(), 0);
        delete m_device;
        m_ticker.stop();
        m_learning.clear();
        m_down.clear();
        m_faders.clear();
        m_lit.clear();
    }
    again();
}

// ---------- the layout ----------

QString Controller::controlOf(int status, int a) {
    const QString ch = QString::number(status & 0xf);
    switch (status & 0xf0) {
    case 0x80:
    case 0x90: return "note:" + ch + ":" + QString::number(a);
    case 0xb0: return "cc:" + ch + ":" + QString::number(a);
    case 0xe0: return "bend:" + ch;
    default: return {};
    }
}

QString Controller::words(const QString &control) {
    const QStringList c = control.split(':');
    if (c.size() < 2)
        return {};
    const int ch = c[1].toInt() + 1;
    if (c[0] == "bend")
        return tr("Fader, channel %1").arg(ch);
    return (c[0] == "note" ? tr("Button %1, channel %2") : tr("Control %1, channel %2")).arg(c.value(2)).arg(ch);
}

QJsonObject Controller::layoutOf(const QJsonObject &from) {
    if (!from["controls"].isObject() || !from["decks"].isObject())
        return {};
    static const QRegularExpression is("^((note|cc):([0-9]|1[0-5]):([0-9]{1,2}|1[01][0-9]|12[0-7])|bend:([0-9]|1[0-5]))$");
    const QJsonObject c = from["controls"].toObject(), d = from["decks"].toObject();
    QJsonObject controls, decks;
    QSet<QString> used;
    for (auto it = c.begin(); it != c.end(); ++it) {
        const QString v = it->toString();
        // a control does one thing; a shortcut may still be without one
        if (known(it.key()) && (v.isEmpty() ? it.key().startsWith("pad:") : is.match(v).hasMatch() && !used.contains(v))) {
            controls[it.key()] = v;
            if (!v.isEmpty())
                used << v;
        }
    }
    for (const char *k : {"a", "b"})
        if (const QString v = d[k].toString(); !v.isEmpty())
            decks[k] = v;
    QJsonArray follows;
    for (const QJsonValue &v : from["follows"].toArray())
        if (const QString fn = v.toString(); isLevel(fn) && controls.contains(fn) && !follows.contains(fn))
            follows << fn;
    QJsonObject layout{{"ovdj-controller", 1}, {"decks", decks}, {"controls", controls}};
    if (!follows.isEmpty())
        layout["follows"] = follows;
    return layout;
}

void Controller::keep(const QJsonObject &layout) {
    m_layout = layout;
    m_layout["ovdj-controller"] = 1;
    m_settings->setLayout(m_layout);
    again();
}

void Controller::setDeck(const QString &which, const QString &lane) {
    if (which != "a" && which != "b")
        return;
    QJsonObject l = m_layout, d = l["decks"].toObject();
    lane.isEmpty() ? d.remove(which) : void(d[which] = lane);
    l["decks"] = d;
    // another lane has another level: the fader takes hold of it anew
    m_faders[which + ".level"].held = false;
    keep(l);
}

void Controller::learn(const QString &fn) {
    if (!fn.isEmpty() && (!known(fn) || !enabled()))
        return;
    m_learning = fn;
    if (fn.startsWith("pad:") && !m_layout["controls"].toObject().contains(fn)) {
        QJsonObject l = m_layout, c = l["controls"].toObject();
        c[fn] = "";
        l["controls"] = c;
        return keep(l);
    }
    emit changed();
}

void Controller::learned(const QString &fn, const QString &control) {
    QJsonObject l = m_layout, c = l["controls"].toObject();
    if (const QString had = functionOf(control); !had.isEmpty() && had != fn)
        had.startsWith("pad:") ? void(c[had] = "") : c.remove(had);
    // the light of the control it had goes out
    if (const QString old = c[fn].toString(); !old.isEmpty() && old != control && m_lit.take(old))
        if (const QStringList o = old.split(':'); o.size() == 3 && m_device)
            m_device->send((o[0] == "note" ? 0x90 : 0xb0) | o[1].toInt(), o[2].toInt(), 0);
    c[fn] = control;
    l["controls"] = c;
    m_learning.clear();
    m_faders.remove(fn);
    m_lit.remove(control);
    keep(l);
}

void Controller::clear(const QString &fn) {
    QJsonObject l = m_layout, c = l["controls"].toObject();
    if (const QStringList o = c[fn].toString().split(':'); o.size() == 3 && m_lit.take(c[fn].toString()) && m_device)
        m_device->send((o[0] == "note" ? 0x90 : 0xb0) | o[1].toInt(), o[2].toInt(), 0);
    c.remove(fn);
    l["controls"] = c;
    if (m_learning == fn)
        m_learning.clear();
    m_faders.remove(fn);
    keep(l);
}

void Controller::setFollows(const QString &fn, bool on) {
    if (!isLevel(fn) || on == follows(fn))
        return;
    QJsonObject l = m_layout;
    QJsonArray all;
    for (const QJsonValue &v : l["follows"].toArray())
        if (v.toString() != fn)
            all << v;
    if (on)
        all << fn;
    all.isEmpty() ? l.remove("follows") : void(l["follows"] = all);
    m_faders.remove(fn);
    keep(l);
}

// ---------- a ready layout ----------

namespace {
enum class Known { None, NanoKontrol2, DdjFlx4 };
Known knownAs(const QString &device) {
    return device.contains("nanoKONTROL2", Qt::CaseInsensitive) ? Known::NanoKontrol2 : device.contains("DDJ-FLX4", Qt::CaseInsensitive) ? Known::DdjFlx4 : Known::None;
}

/// The DDJ-FLX4: deck 1 on channel 1 and deck 2 on channel 2, what they share on channel 7, the pads (mode HOT CUE) on 8 and 10.
QJsonObject flx4(const QStringList &lanes) {
    QJsonObject c{{"browse", "cc:6:64"}, {"ear.blend", "cc:6:12"}, {"a.load", "note:6:70"}, {"b.load", "note:6:71"}};
    for (const int deck : {0, 1}) {
        const QString d = deck ? "b." : "a.", note = QString("note:%1:").arg(deck);
        c[d + "play"] = note + "11";
        c[d + "pfl"] = note + "84";
        c[d + "then"] = note + "88";
        c[d + "level"] = QString("cc:%1:19").arg(deck);
    }
    for (int i = 0; i < std::min<int>(lanes.size(), 16); ++i)
        c["pad:" + lanes[i]] = QString("note:%1:%2").arg(i < 8 ? 7 : 9).arg(i % 8);
    return c;
}
} // namespace

bool Controller::ready() const {
    return plugged() && knownAs(device()) != Known::None && m_layout["controls"].toObject().isEmpty();
}

QString Controller::readyHint() const {
    switch (knownAs(device())) {
    case Known::NanoKontrol2: return tr("Faders 1 to 7 and their M buttons: the buses. Fader 8: the master.");
    case Known::DdjFlx4: return tr("The decks as they are marked, SYNC hands over, and the pads are the shortcuts.");
    default: return {};
    }
}

void Controller::useReady() {
    if (!ready())
        return;
    if (knownAs(device()) == Known::DdjFlx4) {
        QJsonObject l = m_layout;
        l["controls"] = flx4(lanes());
        m_faders.clear();
        return keep(l);
    }
    // The nanoKONTROL2 as it comes from the factory: all on channel 1, faders 0 to 7, mutes 48 to 55, stop 42. Its lights follow only
    // with LED mode "External", set in Korg's own editor.
    const QVariantMap mix = m_game->mixer();
    QJsonObject l = m_layout, c;
    int i = 0;
    for (const QVariant &v : mix.value("strips").toList()) {
        if (i == 7) // the eighth is the master's
            break;
        const QVariantMap s = v.toMap();
        c[QString("bus:%1.fader").arg(s.value("ch").toInt())] = QString("cc:0:%1").arg(i);
        if (s.value("mutes").toBool())
            c[QString("bus:%1.mute").arg(s.value("ch").toInt())] = QString("cc:0:%1").arg(48 + i);
        ++i;
    }
    if (mix.value("masters").toBool())
        c["master.fader"] = "cc:0:7";
    c["stop"] = "cc:0:42";
    l["controls"] = c;
    m_faders.clear();
    keep(l);
}

void Controller::save(const QUrl &file) {
    QSaveFile f(file.toLocalFile());
    if (!f.open(QIODevice::WriteOnly) || f.write(QJsonDocument(m_layout).toJson()) < 0 || !f.commit())
        emit toast(tr("Could not save the layout: %1").arg(f.errorString()));
    else
        emit toast(tr("Saved the layout: %1").arg(file.toLocalFile()));
}

void Controller::load(const QUrl &file) {
    QFile f(file.toLocalFile());
    if (!f.open(QIODevice::ReadOnly))
        return emit toast(tr("Could not read it: %1").arg(f.errorString()));
    const QJsonObject o = QJsonDocument::fromJson(f.read(1 << 20)).object();
    const QJsonObject l = o["ovdj-controller"].toInt() == 1 ? layoutOf(o) : QJsonObject();
    if (l.isEmpty())
        return emit toast(tr("That file is not a layout for a controller"));
    m_learning.clear();
    m_faders.clear();
    m_lit.clear();
    keep(l);
    emit toast(tr("Loaded the layout"));
}

QString Controller::functionOf(const QString &control) const {
    const QJsonObject c = m_layout["controls"].toObject();
    for (auto it = c.begin(); it != c.end(); ++it)
        if (it->toString() == control)
            return it.key();
    return {};
}

// ---------- the lanes ----------

QStringList Controller::lanes() const {
    QStringList all;
    for (int i = 0; i < m_game->pads()->count(); ++i)
        if (const QString n = m_game->pads()->get(i).value("name").toString(); !all.contains(n))
            all << n;
    return all;
}

QString Controller::laneNamed(const QString &name) const {
    for (int i = 0; !name.isEmpty() && i < m_game->pads()->count(); ++i)
        if (const QVariantMap p = m_game->pads()->get(i); p.value("name").toString() == name)
            return p.value("addr").toString();
    return {};
}

QString Controller::laneOf(const QString &fn) const {
    if (fn.startsWith("pad:"))
        return laneNamed(fn.mid(4));
    return fn.startsWith("a.") || fn.startsWith("b.") ? laneNamed(deck(fn.left(1))) : QString();
}

int Controller::busOf(const QString &fn) {
    return fn == "master.fader" ? 0 : fn.startsWith("bus:") ? fn.mid(4).section('.', 0, 0).toInt() : -1;
}

QVariantMap Controller::strip(int ch) const {
    for (const QVariant &v : m_game->mixer().value("strips").toList())
        if (const QVariantMap s = v.toMap(); s.value("ch").toInt() == ch)
            return s;
    return {};
}

double Controller::levelOf(const QString &fn) const {
    if (const int ch = busOf(fn); ch == 0) {
        const QVariantMap mix = m_game->mixer();
        return mix.value("masters").toBool() ? std::clamp(mix.value("master").toDouble(), 0.0, 1.0) : -1;
    } else if (ch > 0) {
        const QVariantMap s = strip(ch);
        return s.isEmpty() ? -1 : std::clamp(s.value("level").toDouble(), 0.0, 1.0);
    }
    if (fn == "ear.blend" || fn == "ear.level") {
        const QVariantMap h = m_game->headphones();
        return h.isEmpty() ? -1 : std::clamp(h.value(fn == "ear.blend" ? "blend" : "level").toDouble(), 0.0, 1.0);
    }
    const QString addr = laneOf(fn);
    // a fader's top is 1: a lane set louder than that is taken hold of there
    return addr.isEmpty() ? -1 : std::clamp(m_game->lane(addr).value("volume").toDouble(1), 0.0, 1.0);
}

bool Controller::lit(const QString &fn) const {
    if (!m_game->up())
        return false;
    if (fn == "announce")
        return m_game->announce().value("on").toBool();
    if (const int ch = busOf(fn); ch > 0)
        return fn.endsWith(".mute") && strip(ch).value("muted").toBool();
    const QString addr = laneOf(fn);
    if (addr.isEmpty() || (fn.endsWith(".load") && !fn.startsWith("pad:")))
        return false;
    if (fn.endsWith(".pfl"))
        return m_game->headphones().value("lanes").toStringList().contains(addr);
    if (fn.endsWith(".then") && !fn.startsWith("pad:"))
        return m_game->canHandOver(addr);
    return m_game->padOf(addr).value("st").toString() == "playing";
}

QVariantList Controller::rows() const {
    QVariantList all;
    const auto add = [&](const QString &fn, const QString &group, const QString &name) {
        const bool level = isLevel(fn);
        all << QVariantMap{{"fn", fn}, {"group", group}, {"name", name}, {"kind", level ? "level" : isTurn(fn) ? "turn" : "button"}, {"control", words(control(fn))},
                           {"on", !level && !isTurn(fn) && lit(fn)}, {"level", level ? std::max(0.0, levelOf(fn)) : 0.0}, {"held", m_faders.value(fn).held},
                           {"follows", level && follows(fn)}};
    };
    for (const Fn &f : Fixed) {
        const QString fn = f.fn;
        const QString g = fn.startsWith("a.") ? tr("Deck A") + (deckA().isEmpty() ? QString() : " · " + deckA())
            : fn.startsWith("b.") ? tr("Deck B") + (deckB().isEmpty() ? QString() : " · " + deckB())
            : fn.startsWith("ear.") ? tr("Headphones") : tr("Everywhere");
        add(fn, g, tr(f.name));
    }
    const QJsonObject c = m_layout["controls"].toObject();
    const QVariantMap mix = m_game->mixer();
    QSet<int> there;
    for (const QVariant &v : mix.value("strips").toList()) {
        const QVariantMap s = v.toMap();
        const int ch = s.value("ch").toInt();
        const QString bus = QString("bus:%1.").arg(ch), name = s.value("name").toString();
        there << ch;
        add(bus + "fader", tr("Mixer"), tr("%1: fader").arg(name));
        if (s.value("mutes").toBool() || c.contains(bus + "mute"))
            add(bus + "mute", tr("Mixer"), tr("%1: mute").arg(name));
    }
    // set for a bus that is not here, or not shown: it can be taken away
    for (auto it = c.begin(); it != c.end(); ++it)
        if (const int ch = busOf(it.key()); ch > 0 && !there.contains(ch))
            add(it.key(), tr("Mixer"), (it.key().endsWith(".fader") ? tr("%1: fader") : tr("%1: mute")).arg(tr("Bus %1").arg(ch)));
    if (mix.value("masters").toBool() || c.contains("master.fader"))
        add("master.fader", tr("Mixer"), tr("%1: fader").arg(tr("Master")));
    for (auto it = c.begin(); it != c.end(); ++it)
        if (it.key().startsWith("pad:"))
            add(it.key(), tr("Shortcuts"), it.key().mid(4));
    return all;
}

// ---------- what comes from the controller ----------

void Controller::take(int status, int a, int b) {
    const int kind = status & 0xf0;
    QString c = controlOf(status, a);
    if (c.isEmpty())
        return;
    if (!m_learning.isEmpty()) {
        const bool level = isLevel(m_learning);
        // a button goes down; a fader or knob moves. A button may be a control change as well: then it says 127.
        // Of a fader in two halves the fine one (32 above) is never learned: a coarse one below it moves too.
        // A knob without ends says a step at once, never 0.
        if (isTurn(m_learning) ? kind == 0xb0 && stepsOf(b) != 0 : level ? kind == 0xe0 || (kind == 0xb0 && !(a >= 32 && a < 64)) : (kind == 0x90 && b > 0) || (kind == 0xb0 && b == 127))
            learned(m_learning, c);
        return;
    }
    const QString fn = functionOf(c);
    if (fn.isEmpty())
        return;
    if (isTurn(fn)) {
        if (const int n = kind == 0xb0 ? stepsOf(b) : 0)
            emit browsed(n);
        return;
    }
    if (isLevel(fn))
        return move(fn, (kind == 0xe0 ? (b << 7 | a) / 16383.0 : b / 127.0));
    const bool down = kind == 0x90 ? b > 0 : kind == 0xb0 && b >= 64;
    if (down == m_down.contains(fn))
        return;
    down ? void(m_down.insert(fn)) : void(m_down.remove(fn));
    press(fn, down);
    // many controllers change a button's light themselves when it is let go
    if (!down)
        m_lit.remove(c);
    lights();
}

/// Controllers say a step in two ways: 1, 2 … down and 127, 126 … up, or 65, 66 … and 63, 62 … from 64. No hand turns 32
/// steps between two messages, so what is near 64 is of the second kind.
int Controller::stepsOf(int b) {
    return b > 32 && b < 96 ? b - 64 : b < 64 ? b : b - 128;
}

void Controller::press(const QString &fn, bool down) {
    if (fn == "announce")
        return m_announce.press(down);
    if (!down || !m_game->up())
        return;
    if (fn == "stop")
        return m_game->stopMusic();
    if (fn == "stopnow")
        return m_game->stopNow();
    if (const int ch = busOf(fn); ch > 0) {
        if (strip(ch).isEmpty())
            return emit toast(tr("There is no bus %1 on the Mixer page").arg(ch));
        return m_game->setMute(ch, !lit(fn));
    }
    const QString addr = laneOf(fn);
    if (addr.isEmpty()) {
        const QString name = fn.startsWith("pad:") ? fn.mid(4) : deck(fn.left(1));
        return emit toast(name.isEmpty() ? tr("Deck %1 has no shortcut: choose one in Setup › Controllers").arg(fn.left(1).toUpper()) : tr("There is no shortcut %1 now").arg(name));
    }
    if (fn.startsWith("pad:") || fn.endsWith(".play"))
        m_game->tapPad(addr);
    else if (fn.endsWith(".pfl"))
        m_game->setPfl(addr, !lit(fn));
    else if (fn.endsWith(".then"))
        m_game->handOverFrom(addr);
    else if (fn.endsWith(".load"))
        emit loadPressed(addr);
}

void Controller::move(const QString &fn, double x) {
    Fader &f = m_faders[fn];
    const double before = f.at, is = levelOf(fn);
    const qint64 t = nowMs();
    f.at = x;
    if (is < 0 || !m_game->up()) {
        f.held = false;
        return;
    }
    const bool shows = follows(fn);
    if (shows) {
        // the motor on its way, and where it stops: no hand
        if (f.goal >= 0 && (t - f.told < FollowMs || std::abs(x - f.goal) <= Stops))
            return;
        f.goal = -1;
        f.held = true; // it is where the level is
    }
    // somebody else set the level while the fader rested
    if (!shows && f.held && t - f.moved > RestMs && std::abs(is - f.sent) > 0.01)
        f.held = false;
    f.moved = t;
    if (!f.held) {
        f.held = std::abs(x - is) <= Near || (before >= 0 && (before - is) * (x - is) <= 0);
        if (!f.held)
            return;
        emit changed();
    }
    f.sent = x;
    if (fn == "ear.blend")
        return m_game->setEarBlend(x);
    if (fn == "ear.level")
        return m_game->setEarLevel(x);
    if (const int ch = busOf(fn); ch >= 0)
        return m_game->setFader(ch, x);
    m_left[laneOf(fn)] = x;
    if (!m_send.isActive()) {
        flush();
        m_send.start();
    }
}

void Controller::flush() {
    if (m_left.isEmpty())
        return;
    const auto all = std::exchange(m_left, {});
    for (auto it = all.cbegin(); it != all.cend(); ++it)
        m_ovcp->request(QString("MIXER %1 VOLUME %2 %3").arg(it.key(), QString::number(it.value(), 'f', 3)).arg(FadeMs), [self = QPointer<Controller>(this)](const OvcpMessage &m) {
            if (self && !m.ok())
                emit self->toast(m.code == 503 ? tr("This screen may not do that (pair it with the server)") : tr("Level: %1").arg(m.head));
        });
    m_send.start();
}

// ---------- its lights ----------

/// Those that can show their level are told it, when neither a hand nor a motor moves them.
void Controller::follow() {
    if (!m_game->up())
        return;
    const qint64 t = nowMs();
    for (const QJsonValue &v : m_layout["follows"].toArray()) {
        const QString fn = v.toString();
        const QStringList p = control(fn).split(':');
        const double is = levelOf(fn);
        Fader &f = m_faders[fn];
        if (p.size() < 2 || is < 0 || t - f.moved < RestMs || t - f.told < FollowMs)
            continue;
        // there already, or as near as its motor came
        if ((f.at >= 0 && std::abs(f.at - is) <= 1 / 127.0) || (std::abs(f.goal - is) < 0.004 && std::abs(f.at - is) <= Stops))
            continue;
        f.at = f.goal = is;
        f.told = t;
        f.held = true;
        if (const int ch = p[1].toInt(), fine = qRound(is * 16383); p[0] == "bend")
            m_device->send(0xe0 | ch, fine & 127, fine >> 7);
        else
            m_device->send(0xb0 | ch, p.value(2).toInt(), qRound(is * 127));
    }
}

void Controller::lights() {
    if (!plugged())
        return;
    follow();
    const QJsonObject all = m_layout["controls"].toObject();
    for (auto it = all.begin(); it != all.end(); ++it) {
        const QString c = it->toString();
        const QStringList p = c.split(':');
        if (isLevel(it.key()) || isTurn(it.key()) || p.size() != 3)
            continue;
        const bool on = lit(it.key());
        if (const auto was = m_lit.constFind(c); was != m_lit.cend() && *was == on)
            continue;
        m_lit[c] = on;
        m_device->send((p[0] == "note" ? 0x90 : 0xb0) | p[1].toInt(), p[2].toInt(), on ? 127 : 0);
    }
}

void Controller::again() {
    m_announce.bringBack();
    lights();
    emit changed();
}
