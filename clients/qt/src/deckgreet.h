#pragma once
// The greeting on the keys when a Stream Deck is connected (SD-32, #398): the splash's puck, bandy ball and skate (#348,
// qml/splashart.js) come in over the keys, meet in the middle and become a record, which turns once; then the keys turn into the
// shortcuts, a column at a time from the left. The drawing goes on behind the gaps between the keys.

#include "deckkeys.h"

#include <QImage>
#include <QList>

namespace Deck {

/// How long the greeting is, in seconds.
constexpr double GreetSeconds = 1.65;
/// The picture of each key of a deck, Size × Size, at `t` seconds; `keys` are the pictures the keys end with.
QList<QImage> greeting(const Model &deck, double t, const QString &skin, const QList<QImage> &keys);

} // namespace Deck
