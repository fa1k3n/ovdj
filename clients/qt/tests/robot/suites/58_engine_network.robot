*** Settings ***
Documentation     Which network a portable kit is on (#655), and how loud its sound card is (#736, Setup › Sound), with the kit's own program and stand-ins for NetworkManager and the card: the desk says so before, while
...               and after it joins a venue's, and why when it is back on its own.
Resource          ../resources/common.resource
Library           ../KitStandIn.py
Suite Setup       Start With A Kit
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove The Kit
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Kit
    Make A Kit    1.0
    Start OV DJ Desktop
    Go To Setup    network

Choose Level
    [Arguments]    ${level}
    Click    output-level
    Click    output-level-${level}

*** Test Cases ***
A Phone Is Let In With Two Codes
    [Tags]    DC-191    RP-233
    Go To Setup    server
    Should Not Be Visible    pair-code
    Click    pair-show
    Should Be Visible    pair-code-drawn
    Should Be Visible    pair-wifi-code-drawn
    Should Be Visible    pair-shown
    OVCP Log Should Contain    PAIR LINK ROLE VOLUNTEER
    Take Screenshot    pair-codes
    Click    pair-role-viewer
    OVCP Log Should Contain    PAIR LINK ROLE VIEWER
    Text Should Contain    pair-role-says    change nothing
    Text Should Be    pair-show    Hide the codes
    Click    pair-show
    Should Not Be Visible    pair-code
    Should Not Be Visible    pair-shown
    Go To Setup    network

It Joins The Venue's, And Says Where It Is Reached
    [Tags]    DC-183    RP-122
    Text Should Be    engine-network-title    On its own network, OV DJ
    Text Should Be    engine-network-text    At 10.42.0.1 (ovdj.local)
    Take Screenshot    network-own
    Other Client Sends    NETWORK JOIN "Norrvik Arena" arena1234
    Text Should Be    engine-network-title    Joining Norrvik Arena …
    Take Screenshot    network-connecting
    Text Should Be    engine-network-title    On Norrvik Arena    15s
    Text Should Be    engine-network-text    At 192.168.7.31 (ovdj.local)
    Should Not Be Visible    engine-network-wrong
    Take Screenshot    network-venue
    # nobody gets that network's password from Engine
    Go To Setup    server
    Click    pair-show
    Should Be Visible    pair-code
    Should Not Be Visible    pair-wifi-code
    Take Screenshot    pair-codes-venue
    Click    pair-show
    Go To Setup    network

It Is Gone, And The Desk Says Why
    [Tags]    DC-183    RP-223
    The Venues Network Is Gone
    Text Should Be    engine-network-title    On its own network, OV DJ    10s
    Text Should Be    engine-network-wrong    The network Norrvik Arena is gone, so Engine makes its own.
    Take Screenshot    network-gone

A Wrong Password Is Said
    [Tags]    DC-183    RP-122
    Other Client Sends    NETWORK JOIN "Norrvik Arena" wrong1234
    Text Should Be    engine-network-title    Joining Norrvik Arena …
    Text Should Contain    engine-network-wrong    Could not join Norrvik Arena, so Engine makes its own network again: check the password.    15s
    Text Should Be    engine-network-title    On its own network, OV DJ

The Output Level Is Line Until Somebody Chooses
    [Tags]    DC-186    RP-230
    Go To Setup    sound
    Text Should Be    output-level    Line (−10)
    Text Should Contain    output-level-says    most small mixers
    Take Screenshot    output-level
    Click    output-level
    Take Screenshot    output-level-list
    Click    output-level-mic
    Text Should Contain    output-level-says    phantom power (48 V) off    5s
    Text Should Be    output-level    Mic (−40)
    The Sound Card Should Have Been Told    mic    1

Louder From The Headphones Asks First
    [Tags]    DC-186
    Choose Level    headphones
    Text Should Contain    output-level-says    earbuds    5s
    The Sound Card Should Have Been Told    headphones    2
    Choose Level    line+4
    Text Should Be    output-level-yes    Change to Line (+4)
    # the list has what is on until the answer is yes (#912)
    Text Should Be    output-level    Headphones
    Text Should Contain    output-level-says    earbuds
    Text Should Be    output-level-ask    Louder: take the earbuds off first
    Take Screenshot    output-level-louder
    The Sound Card Should Have Been Told    headphones    2
    Click    output-level-no
    Should Not Be Visible    output-level-ask
    Text Should Be    output-level    Headphones
    Choose Level    line-10
    Click    output-level-yes
    Text Should Contain    output-level-says    most small mixers    5s
    The Sound Card Should Have Been Told    line-10    3

While Music Plays Every Step Up Asks First
    [Documentation]    #912: one slip in the list, and the arena was suddenly much louder.
    [Tags]    DC-186
    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Other Client Sends    PLAY 1-60
    Should Be Visible    now-bar
    Choose Level    line+4
    Text Should Be    output-level-ask    Music plays, and this is louder
    Text Should Be    output-level    Line (−10)
    Take Screenshot    output-level-playing
    Click    output-level-no
    Should Not Be Visible    output-level-ask
    Choose Level    mic
    Text Should Be    output-level    Mic (−40)    5s
    Should Not Be Visible    output-level-ask
    Choose Level    line-10
    Text Should Be    output-level-ask    Music plays, and this is louder
    Text Should Be    output-level    Mic (−40)
    Click    output-level-yes
    Text Should Be    output-level    Line (−10)    5s
    The Sound Card Should Have Been Told    line-10    5
    # somebody else changes it meanwhile: what was asked is not asked any more (#1046)
    Choose Level    line+4
    Should Be Visible    output-level-ask
    Other Client Sends    OUTPUTLEVEL MIC
    Text Should Be    output-level    Mic (−40)    5s
    Should Not Be Visible    output-level-ask
    Other Client Sends    OUTPUTLEVEL LINE-10
    Text Should Be    output-level    Line (−10)    5s
    Other Client Sends    STOP 1-60

Another Device Changes It
    [Tags]    DC-186    RP-230
    Other Client Sends    OUTPUTLEVEL MIC
    Text Should Be    output-level    Mic (−40)    5s

A Card That Does Not Take It
    [Tags]    DC-186    RP-230
    The Sound Card Takes Nothing
    Choose Level    line+4
    Text Should Be    output-level    Mic (−40)    5s
    Text Should Contain    output-level-says    phantom
