#pragma once
// The Announce button of a control surface (#273, #384): held, or on and off, as the setting says. With a microphone the
// server lowers the music for as long as it is talked into (#158); without one the desk does.

class OvcpGame;
class Settings;

class Announcer {
public:
    Announcer(OvcpGame *game, Settings *settings) : m_game(game), m_settings(settings) {}
    void press(bool down);
    /// The server is there again: music that was still low when the button was let go comes back up.
    void bringBack();

private:
    OvcpGame *m_game;
    Settings *m_settings;
    bool m_on = false, m_talks = false, m_bringBack = false;
};
