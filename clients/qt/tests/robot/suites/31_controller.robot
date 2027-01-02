*** Settings ***
Documentation     A DJ controller over MIDI (#273) in the desktop app, against a real ovdj-engine: its controls are learned in Setup,
...               then they play, listen first and set levels, and their lights show what the server says.
...               The controller is a fake one in memory (OVDJ_MIDI_DEVICE=fake); the automation port presses it.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop With OVCP
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start OV DJ Desktop With OVCP
    Start OVCP Server
    Start Client
    Client Should Be Connected
    OVCP Should Be Connected

Tap Button
    [Arguments]    ${note}
    Controller Sends    0x90    ${note}    127
    Controller Sends    0x80    ${note}    0

*** Test Cases ***
It Is Not Used Until It Is Added
    [Tags]    DC-111    DC-154
    Add A Controller    midi
    Text Should Be    control-1-name    Test controller
    Text Should Be    control-status    Connected
    Controller Is Plugged    false
    Text Should Contain    control-status    Not found
    Controller Is Plugged    true
    Text Should Be    control-status    Connected
    Click    control-1-on
    Should Be Disabled    ctl-a.play-set
    Click    control-1-on
    Text Should Be    control-status    Connected

A Control Is Learned, And Esc Leaves It As It Was
    [Tags]    DC-112
    Click    ctl-deck-a-0
    Click    ctl-a.play-set
    Text Should Be    ctl-a.play-control    Press a button…
    Take Screenshot    controller-learn
    Tap Button    11
    Text Should Be    ctl-a.play-control    Button 11, channel 1
    Click    ctl-a.play-set
    Press Key    Escape
    Text Should Be    ctl-a.play-control    Button 11, channel 1
    Click    ctl-a.level-set
    Controller Sends    0xb0    19    0
    Text Should Be    ctl-a.level-control    Control 19, channel 1

It Plays Its Deck, And The Light Follows The Server
    [Tags]    DC-113    DC-114
    ${reply}=    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Should Start With    ${reply}    202
    Controller Light Should Be    note:0:11    0
    Tap Button    11
    OVCP Log Should Contain    → PLAY 1-60${SPACE}${SPACE}\[REQ
    Controller Light Should Be    note:0:11    127
    Take Screenshot    controller-set
    # Esc leaves the control as it was, and does not stop the music
    Click    ctl-a.pfl-set
    Text Should Be    ctl-a.pfl-control    Press a button…
    Press Key    Escape
    Text Should Be    ctl-a.pfl-control    Not set
    Sleep    300ms
    OVCP Log Should Not Contain    → STOP
    Controller Light Should Be    note:0:11    127
    # stopped from another screen: the light goes out
    Other Client Sends    STOP 1-60
    Controller Light Should Be    note:0:11    0

A Fader Takes Hold At The Level That Is Set
    [Tags]    DC-115
    Other Client Sends    MIXER 1-60 VOLUME 0.5
    Sleep    300ms
    Controller Sends    0xb0    19    20
    Sleep    300ms
    OVCP Log Should Not Contain    → MIXER 1-60 VOLUME
    Controller Sends    0xb0    19    100
    OVCP Log Should Contain    → MIXER 1-60 VOLUME 0.787 20

The Knob Goes Through The Songs And The Load Button Adds One
    [Tags]    DC-121
    Open Controller    1
    Click    ctl-browse-set
    Text Should Be    ctl-browse-control    Turn the knob…
    Controller Sends    0xb0    64    1
    Text Should Be    ctl-browse-control    Control 64, channel 1
    Click    ctl-a.load-set
    Tap Button    70
    # from another page: the first press opens Media and adds nothing
    Go To    in-game
    Tap Button    70
    Should Be Visible    media-song-1
    Sleep    300ms
    OVCP Log Should Not Contain    → LOADBG 1-60
    Click    media-song-0
    ${second}=    Get Text    media-song-1
    Controller Sends    0xb0    64    1
    Text Should Be    edit-title    ${second}
    Take Screenshot    controller-browse
    # up again, and no further than the first
    Controller Sends    0xb0    64    127
    Controller Sends    0xb0    64    127
    Controller Sends    0xb0    64    1
    Text Should Be    edit-title    ${second}
    Tap Button    70
    OVCP Log Should Contain    → LOADBG 1-60

A Mixing Surface Moves The Mixer And Shows What Holds
    [Tags]    DC-170    DC-171
    Other Client Sends    MIXER 1 MASTERVOLUME 0.5
    Open Controller    1
    Click    ctl-bus:1.fader-set
    Controller Sends    0xb0    1    0
    Text Should Be    ctl-bus:1.fader-control    Control 1, channel 1
    # below the level: nothing moves until the fader passes it
    Controller Sends    0xb0    1    30
    Sleep    300ms
    OVCP Log Should Not Contain    → MIXER 1 MASTERVOLUME
    Controller Sends    0xb0    1    102
    OVCP Log Should Contain    → MIXER 1 MASTERVOLUME 0.80
    Click    ctl-bus:2.mute-set
    Tap Button    49
    Tap Button    49
    OVCP Log Should Contain    → MIXER 2 MUTE ON
    Controller Light Should Be    note:0:49    127
    Take Screenshot    controller-mixer
    Go To    mixer
    Text Should Be    mixer-1-level    80 %
    Text Should Be    mixer-2-mute    Muted
    Click    mixer-2-mute
    Controller Light Should Be    note:0:49    0

A Motor Fader Goes Where The Level Goes
    [Tags]    DC-172
    Open Controller    1
    Click    ctl-bus:1.fader-follows
    Sleep    700ms
    Other Client Sends    MIXER 1 MASTERVOLUME 0.25
    Controller Light Should Be    cc:0:1    32
    # on its way it says where it is, and nobody is told
    Controller Sends    0xb0    1    60
    Controller Sends    0xb0    1    32
    Sleep    700ms
    OVCP Log Should Not Contain    → MIXER 1 MASTERVOLUME 0.47

Another Tab While It Waits For A Control
    [Documentation]    #1017: nothing waits any more, and the tab changes without a binding loop, which the end of the suite looks for.
    [Tags]    DC-112    DC-85
    Open Controller    1
    Click    ctl-a.play-set
    Text Should Be    ctl-a.play-control    Press a button…
    Go To Setup    game
    Go To Setup    controllers
    Text Should Be    ctl-a.play-control    Button 11, channel 1
