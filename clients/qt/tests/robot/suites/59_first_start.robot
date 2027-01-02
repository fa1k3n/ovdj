*** Settings ***
Documentation     A portable kit's first start (#641), with the kit's own program and a stand-in for NetworkManager: the guide comes by itself, and what is
...               chosen in it, and in Setup › Network, is what the kit gets.
Resource          ../resources/common.resource
Library           ../KitStandIn.py
Suite Setup       Start With A Kit That Is New
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove The Kit
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Kit That Is New
    Make A Kit    1.0    as_it_came=${True}
    Start OV DJ Desktop

Open The Guide Over In-game
    [Documentation]    It comes by itself: Skip is forgotten when the kit is set up, and then the kit is new again.
    The Kit Is Set Up
    Sleep    3s
    The Kit Is New Again
    Should Be Visible    network-guide    10s

The Keys Work
    Should Not Be Visible    network-guide    15s
    Press Key    F1
    Text Should Not Contain    ovcp-np-title    Nothing playing    5s
    Press Key    Escape
    Text Should Be    ovcp-np-title    Nothing playing    10s

*** Test Cases ***
The Guide Comes By Itself, And Can Be Skipped
    [Tags]    DC-185    RP-224
    Should Be Visible    network-guide    5s
    Text Should Be    guide-title    Set up OV DJ Engine
    Text Should Be    guide-country    Sweden
    Take Screenshot    guide
    Click    guide-skip
    Should Not Be Visible    network-guide
    Go To Setup    network
    Text Should Be    network-country    Sweden
    Text Should Be    network-name    OV DJ
    Take Screenshot    setup-network
    Go To    in-game
    Should Not Be Visible    network-guide

A Wrong Password For The Venue's Is Said In The Guide
    [Tags]    DC-185    RP-224
    Go To Setup    network
    Click    network-guide-open
    Click    guide-venue
    Text Should Be    guide-wifi-0    Norrvik Arena    10s
    Should Be Disabled    guide-save
    Click    guide-wifi-0
    Type Into    guide-wifi-password    wrong1234
    Take Screenshot    guide-venue
    Click    guide-save
    Text Should Be    guide-join    Now join the venue's Wi-Fi
    Text Should Be    guide-to-name    Norrvik Arena
    Text Should Contain    guide-wrong    Could not join Norrvik Arena    15s
    Should Be Visible    guide-save

Its Own Name And Password, And The Country
    [Tags]    DC-185    RP-224
    Click    guide-own
    Click    guide-country
    Click    guide-country-CH
    Type Into    guide-name    Norrvik Music
    Type Into    guide-password    short
    Click    guide-save
    Text Should Contain    guide-wrong    8 to 63
    Type Into    guide-password    goal-horn-27
    Take Screenshot    guide-own
    Click    guide-save
    Text Should Be    guide-join    Now join the new Wi-Fi
    Text Should Be    guide-to-password    goal-horn-27
    Take Screenshot    guide-join
    The Kit Should Have    own    Norrvik Music    goal-horn-27    CH
    Should Not Be Visible    network-guide    10s
    Text Should Be    engine-network-title    On its own network, Norrvik Music    10s
    Text Should Be    network-name    Norrvik Music
    Text Should Be    network-country    Switzerland

The Venue's, From Setup
    [Tags]    DC-185    RP-224    RP-122
    Click    network-venue
    Text Should Be    network-wifi-0    Norrvik Arena    10s
    Click    network-wifi-0
    Type Into    network-wifi-password    arena1234
    Take Screenshot    setup-venue
    Click    network-save
    Text Should Be    engine-network-title    On Norrvik Arena    15s
    The Kit Should Have    venue    Norrvik Arena    arena1234    CH
    Take Screenshot    setup-on-venue

Not Over Music
    [Documentation]    The kit is made anew while a song plays: the guide waits until the music has stopped.
    [Tags]    DC-185
    Go To    in-game
    Other Client Sends    LANE SET 1-20 LOOP ON
    ${reply}=    Other Client Sends    PLAY 1-20 goals/rock-the-rink
    Should Start With    ${reply}    202
    The Kit Is New Again
    Sleep    3s
    Should Not Be Visible    network-guide
    Other Client Sends    STOP 1-20
    Should Be Visible    network-guide    10s

The Keys Work Again When The Guide Has Closed
    [Documentation]    #698: closed by Skip, by Esc and by itself. F1 plays the first shortcut, and Esc stops it.
    [Tags]    DC-185    DC-24
    Other Client Sends    LANE SET 1-60 LOOP ON
    Other Client Sends    LOADBG 1-60 goals/rock-the-rink REPLACE
    Click    guide-skip
    The Keys Work
    Open The Guide Over In-game
    Press Key    Escape
    The Keys Work
    Open The Guide Over In-game
    Type Into    guide-password    goal-horn-28
    Click    guide-save
    Text Should Be    guide-join    Now join the new Wi-Fi
    The Keys Work

Esc Stops A Song That Starts While The Guide Is Open
    [Tags]    DC-185
    Open The Guide Over In-game
    ${reply}=    Other Client Sends    PLAY 1-20 goals/rock-the-rink
    Should Start With    ${reply}    202
    Text Should Not Contain    ovcp-np-title    Nothing playing
    Press Key    Escape
    Text Should Be    ovcp-np-title    Nothing playing    10s
    Should Be Visible    network-guide
    Press Key    Escape
    Should Not Be Visible    network-guide

Enter In The List Of Countries Before One Is Chosen
    [Documentation]    #1011: nothing is chosen, and the log has no error, which the end of the suite looks for.
    [Tags]    DC-185
    The Kit Is Set Up
    Sleep    3s
    The Kit Has No Country
    Sleep    3s
    Go To Setup    network
    Text Should Be    network-country    ${EMPTY}    10s
    Click    network-country
    Press Key    Return
    Text Should Be    network-country    ${EMPTY}
    Click    network-country
    Click    network-country-AU
    Text Should Be    network-country    Australia
