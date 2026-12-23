#include "controller.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcprules.h"
#include "settings.h"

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
    return (fn.startsWith("pad:") && fn.size() > 4) || std::any_of(std::begin(Fixed), std::end(Fixed), [&](const Fn &f) { return fn == f.fn; });
}
qint64 nowMs() { return QDateTime::currentMSecsSinceEpoch(); }
}

Controller::Controller(OvcpClient *ovcp, OvcpGame *game, Settings *settings, QObject *parent)
    : QObject(parent), m_ovcp(ovcp), m_game(game), m_settings(settings), m_factory(&MidiDevice::make), m_layout(layoutOf(settings->controllerLayout())) {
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
                announce(false);
            m_down.clear();
            m_faders.clear();
            m_lit.clear();
            again();
        });
        m_ticker.start();
    } else {
        announce(false);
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
    return {{"ovdj-controller", 1}, {"decks", decks}, {"controls", controls}};
}

void Controller::keep(const QJsonObject &layout) {
    m_layout = layout;
    m_layout["ovdj-controller"] = 1;
    m_settings->setControllerLayout(m_layout);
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

double Controller::levelOf(const QString &fn) const {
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
    const QString addr = laneOf(fn);
    if (addr.isEmpty() || (fn.endsWith(".load") && !fn.startsWith("pad:")))
        return false;
    if (fn.endsWith(".pfl"))
        return m_game->headphones().value("lanes").toStringList().contains(addr);
    if (fn.endsWith(".then") && !fn.startsWith("pad:"))
        return m_game->canHandOver(addr);
    return m_game->pads()->byKey("pad:" + addr).value("st").toString() == "playing";
}

QVariantList Controller::rows() const {
    QVariantList all;
    const auto add = [&](const QString &fn, const QString &group, const QString &name) {
        const bool level = isLevel(fn);
        all << QVariantMap{{"fn", fn}, {"group", group}, {"name", name}, {"kind", level ? "level" : isTurn(fn) ? "turn" : "button"}, {"control", words(control(fn))},
                           {"on", !level && !isTurn(fn) && lit(fn)}, {"level", level ? std::max(0.0, levelOf(fn)) : 0.0}, {"held", m_faders.value(fn).held}};
    };
    for (const Fn &f : Fixed) {
        const QString fn = f.fn;
        const QString g = fn.startsWith("a.") ? tr("Deck A") + (deckA().isEmpty() ? QString() : " · " + deckA())
            : fn.startsWith("b.") ? tr("Deck B") + (deckB().isEmpty() ? QString() : " · " + deckB())
            : fn.startsWith("ear.") ? tr("Headphones") : tr("Everywhere");
        add(fn, g, tr(f.name));
    }
    const QJsonObject c = m_layout["controls"].toObject();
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
        return announce(down);
    if (!down || !m_game->up())
        return;
    if (fn == "stop")
        return m_game->stopMusic();
    if (fn == "stopnow")
        return m_game->stopNow();
    const QString addr = laneOf(fn);
    if (addr.isEmpty()) {
        const QString name = fn.startsWith("pad:") ? fn.mid(4) : deck(fn.left(1));
        return emit toast(name.isEmpty() ? tr("Deck %1 has no shortcut: choose one in Setup, Controller").arg(fn.left(1).toUpper()) : tr("There is no shortcut %1 now").arg(name));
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
    // somebody else set the level while the fader rested
    if (f.held && t - f.moved > RestMs && std::abs(is - f.sent) > 0.01)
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

void Controller::announce(bool down) {
    if (down) {
        if (!m_game->up())
            return;
        if (m_settings->deckAnnounce() != "hold" && !m_game->talkReady())
            return m_game->announcePress();
        m_announcing = true;
        m_bringBack = false;
        // with a microphone the server lowers the music for as long as it is talked into (#158)
        m_talks = m_game->talk(true);
        if (!m_talks) {
            m_game->setAnnounceHeld(true);
            m_game->duckHeld(true);
        }
        return;
    }
    if (!std::exchange(m_announcing, false))
        return;
    if (std::exchange(m_talks, false)) {
        m_game->talk(false);
        return;
    }
    m_game->setAnnounceHeld(false);
    m_bringBack = true;
    bringBack();
}

void Controller::bringBack() {
    // let go while the server was away: the music comes back up when it is there again
    if (m_bringBack && m_game->up()) {
        m_bringBack = false;
        m_game->duckHeld(false);
    }
}

// ---------- its lights ----------

void Controller::lights() {
    if (!plugged())
        return;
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
    bringBack();
    lights();
    emit changed();
}
