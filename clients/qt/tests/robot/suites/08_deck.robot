*** Settings ***
Documentation     The Stream Deck XL's keys in the desktop Deck view (requirements/04-sd-stream-deck.md). The tests run without a deck:
...               the engine starts with --no-deck, and the view presses the keys the way the deck would.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ
Suite Teardown    Stop RinkDJ
Test Setup        Go To    deck
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Deck Shows As Not Connected
    [Tags]    SD-02
    Text Should Be    deck-status    No Stream Deck connected
    Text Should Be    status-deck    No deck
    Engine Deck Should Be    connected    false

The Deck View Shows The Default Layout
    [Tags]    SD-03    SD-08
    Text Should Be    deck-key-0-label    Home goal
    Text Should Be    deck-key-7-label    Warm-up
    Text Should Be    deck-key-8-label    Fade out
    # the engine starts with the demo track cued, not playing (SE-17)
    Text Should Be    deck-key-9-label    Play
    Text Should Be    deck-key-10-label    Next
    Text Should Be    deck-key-11-label    Auto
    Text Should Be    deck-key-13-label    Blue Line Blues
    Text Should Be    deck-key-16-big    +1
    Text Should Be    deck-key-18-big    2–1
    Text Should Be    deck-key-21-big    12:47
    Text Should Be    deck-key-22-big    P2
    Text Should Be    deck-key-23-label    New game
    Engine Deck Should Be    keys.0.label    Home goal

A Slot Key Shows The Next Track, The Playing Slot Lit And A Played-Out Slot Gray
    [Tags]    SD-04    SD-08
    Text Should Be    deck-key-0-sub    Top Shelf
    Text Should Be    deck-key-7-sub    All played
    Engine Deck Should Be    keys.2.lit    true
    Engine Deck Should Be    keys.7.gray    true

Pressing Keys In The Deck View Acts On The Game
    [Tags]    SD-06    SD-08
    Click    deck-key-16
    Engine State Should Be    score.home    3    timeout=1s
    Text Should Be    deck-key-18-big    3–1    timeout=1s
    Click    deck-key-17
    Engine State Should Be    score.home    2    timeout=1s
    Click    deck-key-21
    Engine State Should Be    clockRun    true    timeout=1s
    Click    deck-key-21
    Engine State Should Be    clockRun    false    timeout=1s
    Click    deck-key-3
    Engine State Should Be    now.id    pen    timeout=1s
    Text Should Be    deck-key-12-label    Penalty    timeout=1s

The Keys Follow Another Controller Within A Second
    [Tags]    SD-05    SD-08
    Controller Sends    {"cmd":"score","team":"away","delta":1}
    Text Should Be    deck-key-18-big    2–2    timeout=1s
    Controller Sends    {"cmd":"auto","on":false}
    Text Should Be    deck-key-11-sub    Off    timeout=1s
    Controller Sends    {"cmd":"auto","on":true}
    Text Should Be    deck-key-11-sub    On    timeout=1s

New Game Needs A Two Second Hold
    [Tags]    SD-06
    Click    deck-key-23
    Engine State Should Not Be Reset
    Controller Sends    {"cmd":"deck_press","key":23,"down":true}
    Keyword Should Keep Succeeding    1s    Engine State Should Not Be Reset
    Engine State Should Be    score.home    0    timeout=2s
    Engine State Should Be    score.away    0
    Engine State Should Be    period    1

The Deck's Skin And Brightness Are Set In The Engine
    [Tags]    SD-07
    Click    deck-skin-solarized-light
    Engine Deck Should Be    skin    solarized-light
    Click    deck-bright-40
    Engine Deck Should Be    brightness    40
    Click    deck-skin-lcars
    Engine Deck Should Be    skin    lcars

*** Keywords ***
Engine State Should Not Be Reset
    Engine State Should Be    period    2
