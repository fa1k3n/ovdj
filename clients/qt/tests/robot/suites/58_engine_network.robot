*** Settings ***
Documentation     Which network a portable kit is on (#655), with the kit's own program and a stand-in for NetworkManager: the desk says so before, while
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

*** Test Cases ***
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
    Text Should Contain    engine-network-wrong    could not join Norrvik Arena    15s
    Text Should Be    engine-network-title    On its own network, OV DJ
