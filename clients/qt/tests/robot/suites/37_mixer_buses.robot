*** Settings ***
Documentation     Many buses in the mixer (#322): they scroll, the master does not, and each has PFL in the headphones.
Resource          ../resources/common.resource
Suite Setup       Start With Many Buses
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Many Buses
    Give The Venue Headphones
    Give The Venue More Buses    Announcer    Foyer    Dressing rooms    Outdoors    Bar    VIP
    Start OV DJ Desktop
    Go To    mixer

*** Test Cases ***
The Buses Scroll And The Master Stays
    [Tags]    DC-125
    Text Should Be    mixer-8-name    VIP
    Item Property Should Be    mixer-buses    more    true
    ${at}=    Get Property    mixer-master    x
    ${width}=    Get Property    mixer-buses    width
    Should Be True    ${at} >= ${width}
    Take Screenshot    mixer-buses
    # the last one is reached by the bar, and the master is where it was
    Drag Along    mixer-scroll    0.3    0.95
    Click    mixer-8-mute
    OVCP Log Should Contain    → MIXER 8 MUTE ON
    ${scrolled}=    Get Property    mixer-buses    contentX
    Should Be True    ${scrolled} > 0
    Item Property Should Be    mixer-master    x    ${at}
    Take Screenshot    mixer-scrolled
    Click    mixer-8-mute
    Drag Along    mixer-scroll    0.7    0

A Whole Bus Is Heard In The Headphones
    [Tags]    DC-125    DC-96
    Text Should Be    mixer-1-pfl    off
    Click    mixer-1-pfl
    OVCP Log Should Contain    → MIXER 1 PFL ON
    Text Should Be    mixer-1-pfl    on
    Text Should Be    mixer-2-pfl    off
    Take Screenshot    mixer-pfl
    # its lanes say so, and their own buttons are apart from it
    Go To    planning
    Text Should Be    plan-1-60-pfl    bus
    Text Should Be    plan-2-10-pfl    off
    Click    plan-1-60-pfl
    OVCP Log Should Contain    → MIXER 1-60 PFL ON
    Text Should Be    plan-1-60-pfl    on
    Go To    mixer
    Click    mixer-1-pfl
    OVCP Log Should Contain    → MIXER 1 PFL OFF
    Text Should Be    mixer-1-pfl    off
    # another screen does it
    OVCP Send    MIXER 2 PFL ON
    Text Should Be    mixer-2-pfl    on
    OVCP Send    CLEAR PFL
    Text Should Be    mixer-2-pfl    off
    Go To    planning
    Text Should Be    plan-1-60-pfl    off
