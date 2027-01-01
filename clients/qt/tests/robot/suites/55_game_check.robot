*** Settings ***
Documentation     The check before a game (#401): the card on In-game, the page with what to look at, the songs that are not found, a
...               test sound, and an Engine that is gone. Against the web screen's fake server (clients/ovcp-web/dev/fake.mjs --tcp).
Resource          ../resources/common.resource
Library           OperatingSystem
Suite Setup       Start Before A Game
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start Before A Game
    Start Fake OVCP
    Fake    /fake/pregame
    Start Client
    Resize Window    1366    768
    Should Be Visible    ovcp-ingame
    Text Should Be    ovcp-conn    Connected

*** Test Cases ***
Everything In Order Is One Green Line
    [Tags]    DC-179
    Should Be Visible    check-card
    Text Should Be    check-card-title    Ready for the game
    Should Not Be Visible    check-card-brief
    Take Screenshot    check-ready-ingame
    Click    check-card-look
    Should Be Visible    view-check
    Text Should Be    check-title    Ready for the game
    Text Should Contain    check-sound    2 outputs answer
    Text Should Be    check-deck    Not set up here
    Take Screenshot    check-ready
    # In-game in the menu goes back too, though it is lit
    Click    ovcp-nav-in-game
    Should Be Visible    ovcp-ingame

What Is Wrong Is Said With What To Do
    [Tags]    DC-179
    Fake    /fake/check?songs=silent&ovr=none
    Text Should Be    check-card-title    Before the game: 2 things to look at
    Text Should Be    check-card-brief    2 songs are not found · No game in OVR
    Take Screenshot    check-ingame
    Click    check-card-look
    Text Should Be    check-title    2 things to look at
    Text Should Contain    check-note    The first one matters for the game; you can do without the rest.
    Text Should Be    check-songs    2 of 46 songs are not found. No song left to play in: Penalty.
    Take Screenshot    check-look
    Click    check-songs-show
    Text Should Be    check-song-0    two-minutes.mp3
    Text Should Be    check-song-where-0    Penalty · its only song
    Text Should Be    check-song-where-1    Intermission · 1 of 9 songs
    Take Screenshot    check-songs
    # Esc closes it, and the page stays
    Press Key    Escape
    Should Not Be Visible    check-songs-title
    Should Be Visible    view-check
    Click    check-songs-show
    Click    check-song-show-0
    Should Be Visible    view-planning

It Follows What Changes
    [Tags]    DC-179
    Go To    in-game
    Click    check-card-look
    Fake    /fake/check?songs=missing
    Text Should Be    check-title    1 thing to look at
    Text Should Contain    check-note    The game works without it.
    Fake    /fake/output?state=lost&error=unplugged
    Text Should Be    check-title    2 things to look at
    Text Should Contain    check-sound    No output of Music answers.
    Fake    /fake/output?state=ok
    # shortcuts without a song are named (#906)
    Fake    /fake/check?songs=empty
    Text Should Be    check-title    1 thing to look at
    Text Should Be    check-songs    2 shortcuts have no song: Away goal, Penalty.
    Take Screenshot    check-empty
    Fake    /fake/check
    Click    check-again
    Text Should Be    check-title    Ready for the game
    Click    check-close
    Should Be Visible    ovcp-ingame

A Test Sound Only At A Press
    [Tags]    DC-180
    Click    check-card-test
    Should Be Visible    check-sound-title
    ${sent}=    Fake Commands    MIXER 1 OUTPUT
    Should Be Empty    ${sent}
    Text Should Be    check-output-0    Scarlett 2i2 USB
    Text Should Be    check-output-says-1    Muted here: the test is heard anyway
    Click    check-output-test-0
    Fake Should Have Received    MIXER 1 OUTPUT 1 TEST
    Text Should Be    check-output-test-0    Playing …
    Take Screenshot    check-sound
    Text Should Be    check-output-test-0    Test    timeout=4s
    Click    check-sound-close
    Should Not Be Visible    check-sound-title

While Music Plays There Is No Card
    [Tags]    DC-179    DC-180    DC-193
    Go To    in-game
    Should Be Visible    check-card
    Display Should Be Kept On    ${False}
    Click    ovcp-pad-1-60
    Should Not Be Visible    check-card
    # a song that is started while the app is there (#767)
    Display Should Be Kept On
    Should Be Visible    ovcp-meter
    Press Key    Escape
    Should Be Visible    check-card    timeout=8s

The Meter Says What Engine Measures, And Nothing For Spotify
    [Tags]    DC-59    DC-65    SP-15    RP-107
    Fake    /fake/loud?lufs=-9&peak=-2
    Fake    /fake/play?lane=1-20
    Text Should Be    ovcp-meter    −9.0
    Item Property Should Be    ovcp-landscape    moving    true
    Should Not Be Visible    ovcp-unmeasured
    Fake    /fake/play?lane=1-40&clip=spotify:track:fake1&now=1
    Should Be Visible    ovcp-unmeasured
    Text Should Be    ovcp-meter    –
    Should Be Visible    ovcp-bars
    Item Property Should Be    ovcp-landscape    opacity    0
    Take Screenshot    spotify-bars
    Fake    /fake/loud
    Press Key    Escape
    Should Be Visible    check-card    timeout=8s

Closed Until Something New Or A New Game
    [Tags]    DC-192
    Fake    /fake/check
    Go To    in-game
    Text Should Be    check-card-title    Ready for the game
    Click    check-card-close
    Should Not Be Visible    check-card
    Should Be Visible    ovcp-ingame
    Take Screenshot    check-closed
    # it stays so on the way back from another page
    Go To    mixer
    Go To    in-game
    Should Not Be Visible    check-card
    Fake    /fake/check?songs=missing
    Should Be Visible    check-card    timeout=4s
    Text Should Be    check-card-title    Before the game: 1 thing to look at
    Click    check-card-close
    Should Not Be Visible    check-card
    Fake    /fake/check?songs=silent&ovr=none
    Should Be Visible    check-card    timeout=4s
    Fake    /fake/check

In The Light Look
    [Tags]    DC-179
    Fake    /fake/check?songs=silent&ovr=none
    Go To Setup    look
    Click    skin-light
    Go To    in-game
    Text Should Contain    check-card-title    2 things
    Take Screenshot    check-ingame-light
    Click    check-card-look
    Take Screenshot    check-look-light
    Go To Setup    look
    Click    skin-dark
    Go To    in-game
    Fake    /fake/check

Without Engine Nothing Is Guessed
    [Tags]    DC-179
    Click    check-card-look
    Fake    /fake/drop?ms=60000
    Text Should Be    check-title    OV DJ Engine does not answer    timeout=8s
    Text Should Be    check-songs    –
    Text Should Contain    check-engine    Is it on
    Take Screenshot    check-gone

A Computer That May Go To Sleep Is Said
    [Tags]    DC-193
    Stop OV DJ Desktop
    Set Environment Variable    OVDJ_AWAKE    refused
    Start Before A Game
    Text Should Be    check-card-title    Before the game: 1 thing to look at
    Text Should Be    check-card-brief    The computer may go to sleep
    Click    check-card-look
    Text Should Contain    check-awake    Turn off the screen lock and sleep
    Take Screenshot    check-awake
    Go To Setup    look
    Click    skin-light
    Go To    in-game
    Click    check-card-look
    Take Screenshot    check-awake-light
    [Teardown]    Remove Environment Variable    OVDJ_AWAKE
