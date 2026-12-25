#include "announcer.h"

#include "ovcpgame.h"
#include "settings.h"

#include <utility>

void Announcer::press(bool down) {
    if (down) {
        if (!m_game->up())
            return;
        if (m_settings->deckAnnounce() != "hold" && !m_game->talkReady())
            return m_game->announcePress();
        m_on = true;
        m_bringBack = false;
        m_talks = m_game->talk(true);
        if (!m_talks) {
            m_game->setAnnounceHeld(true);
            m_game->duckHeld(true);
        }
        return;
    }
    if (!std::exchange(m_on, false))
        return;
    if (std::exchange(m_talks, false)) {
        m_game->talk(false);
        return;
    }
    m_game->setAnnounceHeld(false);
    m_bringBack = true;
    bringBack();
}

void Announcer::bringBack() {
    if (m_bringBack && m_game->up()) {
        m_bringBack = false;
        m_game->duckHeld(false);
    }
}
