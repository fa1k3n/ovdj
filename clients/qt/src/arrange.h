#pragma once
// In-game as the operator arranged it (#123): where each shortcut and button is, on a grid over the part between the song
// that plays and the Game sheet. A block is a shortcut (its lane, "1-60"), the sound effects together ("sounds"), or
// "announce", "handover", "stop" and "stopnow". Kept in the game type's file as {"1-60": [x, y, width, height], …}.
//
// Nothing ever covers another block, is outside the grid, or is too small to press. A set of places that is not so, or
// that lacks one, is not used at all: then the standard layout shows, with everything on it.

#include <QJsonObject>
#include <QMap>
#include <QRect>
#include <QStringList>

namespace Arrange {
constexpr int Cols = 32, Rows = 24;
using Blocks = QMap<QString, QRect>;

/// The smallest a block may be, in cells.
QSize least(const QString &id);
/// The blocks there are: the shortcuts, "sounds" when there are any, and the buttons.
QStringList ids(const QStringList &pads, bool sounds);
/// As In-game looks when nothing is arranged, on the grid.
Blocks standard(const QStringList &pads, bool sounds);
/// Every one of `ids` has a place, and only they, as the rules above say.
bool valid(const Blocks &b, const QStringList &ids);
/// The places for `ids`: those of others are dropped, one without a place gets the first free one. Empty when there is
/// none, or when `b` is empty or breaks the rules.
Blocks fit(const Blocks &b, const QStringList &ids);
/// A block dragged so that its corner is at `to`: there when it is free, else in trade with the block its middle is on.
/// Unchanged when neither works.
Blocks moved(const Blocks &b, const QString &id, QPoint to);
/// A block made as large as `size`, as far as the grid and the blocks beside it let it.
Blocks resized(const Blocks &b, const QString &id, QSize size);

Blocks read(const QJsonObject &o);
QJsonObject write(const Blocks &b);
} // namespace Arrange
