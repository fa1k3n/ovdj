*** Settings ***
Documentation     This computer's microphone to the arena (#158), against a server that mixes for real. Nothing is recorded and nothing
...               is heard: a tone takes the microphone's place, and the arena's output is one that no computer has.
Resource          ../resources/common.resource
Suite Setup       Start With A Microphone
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Microphone
    Give The Venue Headphones On Desks
    Start OV DJ Desktop    --sound

*** Test Cases ***
The Microphone Is Off By Default And Tried In Setup
    [Tags]    DC-95
    Go To    in-game
    Text Should Be    ovcp-announce    Announce
    Go To Setup    sound
    Should Not Be Visible    mic-state
    Should Not Be Visible    mic-try
    Click    toggle-mic
    Client Setting Should Be    micOn    True
    Text Should Be    mic-state    Ready
    Text Should Contain    mic-input-1    test
    # only while it is held, and the arena hears nothing of it
    Item Property Should Be    mic-level    level    -100
    Press    mic-try
    Item Property Should Be    mic-level    open    true
    Take Screenshot    mic-setup    item=mic-try
    Release    mic-try
    Item Property Should Be    mic-level    open    false
    # what is too quiet is not sent
    Click    mic-gate-more
    Text Should Be    mic-gate-text    -44 dB
    Click    mic-gain-more
    Text Should Be    mic-gain-text    +1 dB
    OVCP Log Should Not Contain    TALK

Announce Is Held To Talk
    [Tags]    DC-95    RP-130
    Go To    in-game
    Text Should Be    ovcp-announce    Hold to talk
    Press    ovcp-announce
    Text Should Be    ovcp-announce    Talking
    Text Should Contain    ovcp-announce-sub    Music at 20%. Let go to stop
    Should Be Visible    ovcp-voice-level
    OVCP Log Should Contain    "property":"DUCK","level":0.2
    Take Screenshot    mic-talking
    Release    ovcp-announce
    Text Should Be    ovcp-announce    Hold to talk
    OVCP Log Should Contain    "property":"DUCK","level":1.0
    # the server did it: no command of the app's own
    OVCP Log Should Not Contain    → MIXER

The Stream Deck's Key Talks Too
    [Tags]    DC-95    SD-28
    Add A Controller    deck
    Stream Deck Should Be    ovcp    true    timeout=10s
    # also when Announce is on and off otherwise
    Click    control-announce-toggle
    Go To    in-game
    Deck Key Should Be    10    sub    Hold to talk
    Press Deck Key    10    hold=1s
    Deck Key Should Be    10    label    Announce
    OVCP Log Should Not Contain    → MIXER
    Text Should Be    ovcp-announce    Hold to talk

One Desk Talks At A Time
    [Tags]    DC-95    RP-130
    Go To    in-game
    Another Desk Talks    tablet    4s
    Text Should Be    ovcp-announce    tablet is talking
    Press    ovcp-announce
    Text Should Contain    ovcp-toast    tablet is talking
    Take Screenshot    mic-busy
    Release    ovcp-announce
    Text Should Be    ovcp-announce    Hold to talk    timeout=6s

The Computer's Own Choice Is Called So In The Language Of Now
    [Tags]    DC-110
    Go To Setup    sound
    Text Should Be    mic-input-0    This computer's own choice
    Go To Setup    look
    Choose Language    sv
    Go To Setup    sound
    Text Should Be    mic-input-0    Datorns eget val
    Go To Setup    look
    Choose Language    en
    Go To Setup    sound
    Text Should Be    mic-input-0    This computer's own choice

Without The Microphone Announce Is As Before
    [Tags]    DC-95
    Go To Setup    sound
    Click    toggle-mic
    Should Not Be Visible    mic-state
    Go To    in-game
    Text Should Be    ovcp-announce    Announce
    Click    ovcp-announce
    Text Should Be    ovcp-announce    Announcing
    OVCP Log Should Contain    → MIXER 1 DUCK 0.20 300
    Click    ovcp-announce
    Text Should Be    ovcp-announce    Announce
