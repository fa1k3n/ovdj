*** Settings ***
Documentation     What moves with the music (#406): the shortcut that plays, on the beat the server measured; a goal's one burst; the
...               mixer's knobs. Other suites run without.
Resource          ../resources/common.resource
Suite Setup       Start With A Beat
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Beat
    ${folder}=    Make Music Folder
    Add A Song With A Beat    ${folder}
    Give The Venue Its Music On Desks
    Start OVCP Server    --sound    --media    ${folder}
    Start Client    --ovcp-terminal    --animate
    OVCP Should Be Connected
    Wait Until Keyword Succeeds    30s    0.5s    The Beats Are Measured
    OVCP Send    LOADBG 1-60 test/two-a-second
    Text Should Be    ovcp-pad-song-1-60    Two A Second

The Beats Are Measured
    ${reply}=    Other Client Sends    MEDIA BEATS test/two-a-second
    Should Match Regexp    ${reply}    "beats":\\[\\d+,\\d+

It Moves Above
    [Arguments]    ${item}    ${property}    ${least}
    ${is}=    Get Property    ${item}    ${property}
    Should Be True    ${is} > ${least}

It Is
    [Arguments]    ${item}    ${property}    ${what}
    ${is}=    Get Property    ${item}    ${property}
    Should Be True    ${is} == ${what}

*** Test Cases ***
A Goal Song Starts With One Burst
    [Tags]    DC-146
    Go To    in-game
    Item Property Should Be    ovcp-pad-burst-1-60    at    -1
    Click    ovcp-pad-1-60
    Wait Until Keyword Succeeds    2s    0.02s    It Moves Above    ovcp-pad-burst-1-60    at    -0.5
    Take Screenshot    burst
    Wait Until Keyword Succeeds    2s    0.05s    It Is    ovcp-pad-burst-1-60    at    -1

The Shortcut That Plays Moves With The Beat
    [Tags]    DC-145
    Wait Until Keyword Succeeds    4s    0.02s    It Moves Above    ovcp-pad-beat-1-60    beat    0.4
    Take Screenshot    beat
    Wait Until Keyword Succeeds    4s    0.02s    It Is    ovcp-pad-beat-1-60    beat    0
    # another shortcut stands still
    It Is    ovcp-pad-beat-1-20    beat    0
    Go To Setup    look
    Sleep    0.5s    the page has come in
    Take Screenshot    beat-setup
    Click    toggle-beat
    Client Setting Should Be    beat    False
    Go To    in-game
    Item Property Should Be    ovcp-pad-beat-1-60    beat    0
    Go To Setup    look
    Click    toggle-beat
    Client Setting Should Be    beat    True

The Knob Glides To A Level Set By Another Screen
    [Tags]    DC-147
    Go To    mixer
    Item Property Should Be    mixer-1    glide    1
    Other Client Sends    MIXER 1 MASTERVOLUME 0.2
    Wait Until Keyword Succeeds    3s    0.01s    It Is    mixer-1    glide    0.2
    Text Should Be    mixer-1-level    20 %
    Other Client Sends    MIXER 1 MASTERVOLUME 1
    Text Should Be    mixer-1-level    100 %
