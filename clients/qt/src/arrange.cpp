#include "arrange.h"

#include <QJsonArray>
#include <algorithm>

namespace Arrange {

static const QRect Grid(0, 0, Cols, Rows);

QSize least(const QString &id) {
    if (id == "announce")
        return {5, 6};
    if (id == "sounds")
        return {6, 4};
    if (id == "handover" || id == "stop" || id == "stopnow")
        return {5, 4};
    return {4, 5};
}

QStringList ids(const QStringList &pads, bool sounds) {
    QStringList all = pads;
    if (sounds)
        all << "sounds";
    return all << "announce" << "handover" << "stop" << "stopnow";
}

static bool taken(const Blocks &b, const QRect &r, const QStringList &but) {
    for (auto it = b.begin(); it != b.end(); ++it)
        if (!but.contains(it.key()) && it->intersects(r))
            return true;
    return false;
}

static bool large(const QString &id, const QRect &r) { return r.width() >= least(id).width() && r.height() >= least(id).height(); }

bool valid(const Blocks &b, const QStringList &ids) {
    if (b.size() != ids.size())
        return false;
    for (const QString &id : ids)
        if (!b.contains(id) || !Grid.contains(b[id]) || !large(id, b[id]) || taken(b, b[id], {id}))
            return false;
    return true;
}

Blocks standard(const QStringList &pads, bool sounds) {
    Blocks b{{"announce", {24, 0, 8, 12}}, {"handover", {24, 12, 8, 4}}, {"stop", {24, 16, 8, 4}}, {"stopnow", {24, 20, 8, 4}}};
    if (sounds)
        b["sounds"] = {0, 20, 24, 4};
    // four beside each other, the first as wide as two; more than fit so are made narrower
    const int high = sounds ? 20 : 24;
    int across = 4;
    while (across < 6 && (pads.size() + across) / across * least("").height() > high)
        ++across;
    const int rows = std::max(1, int(pads.size() + across) / across), w = 24 / across, h = std::min(high / rows, 12);
    for (int i = 0; i < pads.size(); ++i) {
        const int cell = i ? i + 1 : 0;
        b[pads[i]] = {cell % across * w, cell / across * h, i ? w : 2 * w, h};
    }
    return b;
}

Blocks fit(const Blocks &b, const QStringList &ids) {
    if (b.isEmpty())
        return {};
    Blocks out;
    for (const QString &id : ids)
        if (b.contains(id))
            out[id] = b[id];
    for (const QString &id : ids) {
        if (out.contains(id))
            continue;
        // as large as a shortcut usually is, else as small as it may be
        for (const QSize &s : {QSize(6, 7).expandedTo(least(id)), least(id)}) {
            for (int y = 0; y + s.height() <= Rows && !out.contains(id); ++y)
                for (int x = 0; x + s.width() <= Cols && !out.contains(id); ++x)
                    if (!taken(out, {QPoint(x, y), s}, {}))
                        out[id] = {QPoint(x, y), s};
        }
        if (!out.contains(id))
            return {};
    }
    return valid(out, ids) ? out : Blocks();
}

Blocks moved(const Blocks &b, const QString &id, QPoint to) {
    if (!b.contains(id))
        return b;
    Blocks out = b;
    const QRect from = b[id];
    const QRect r(QPoint(std::clamp(to.x(), 0, Cols - from.width()), std::clamp(to.y(), 0, Rows - from.height())), from.size());
    if (!taken(b, r, {id})) {
        out[id] = r;
        return out;
    }
    for (auto it = b.begin(); it != b.end(); ++it)
        if (it.key() != id && it->contains(r.center()) && large(id, *it) && large(it.key(), from)) {
            out[id] = *it;
            out[it.key()] = from;
            break;
        }
    return out;
}

Blocks resized(const Blocks &b, const QString &id, QSize size) {
    if (!b.contains(id))
        return b;
    Blocks out = b;
    const QRect was = b[id];
    const QSize want = size.expandedTo(least(id)).boundedTo({Cols - was.x(), Rows - was.y()});
    // first as wide as there is room for at the height it has, then as high as there is room for at that width
    QRect r = was;
    r.setWidth(std::min(want.width(), was.width()));
    r.setHeight(std::min(want.height(), was.height()));
    while (r.width() < want.width() && !taken(b, r.adjusted(0, 0, 1, 0), {id}))
        r.adjust(0, 0, 1, 0);
    while (r.height() < want.height() && !taken(b, r.adjusted(0, 0, 0, 1), {id}))
        r.adjust(0, 0, 0, 1);
    out[id] = r;
    return out;
}

Blocks read(const QJsonObject &o) {
    Blocks b;
    for (auto it = o.begin(); it != o.end(); ++it) {
        const QJsonArray a = it->toArray();
        if (a.size() == 4)
            b[it.key()] = {a[0].toInt(-1), a[1].toInt(-1), a[2].toInt(), a[3].toInt()};
    }
    return b;
}

QJsonObject write(const Blocks &b) {
    QJsonObject o;
    for (auto it = b.begin(); it != b.end(); ++it)
        o[it.key()] = QJsonArray{it->x(), it->y(), it->width(), it->height()};
    return o;
}
} // namespace Arrange
