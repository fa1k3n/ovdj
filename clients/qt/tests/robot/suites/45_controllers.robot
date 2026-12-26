*** Settings ***
Documentation     Setup › Controllers (#435) in the desktop app, against a real ovdj-engine: controllers are added, as many of a kind as
...               there are and each physical one once, switched on and off, named and removed; and what was set before there was a
...               list is carried over. They are in memory (OVDJ_DECK_DEVICE=fake and the two like it).
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
What Is Plugged In Is Offered, And Added Once
    [Tags]    DC-154
    Go To Setup    controllers
    Should Be Visible    control-none
    Text Should Be    found-1-name    Stream Deck XL
    ${wide}=    Get Property    found-1-name    width
    Should Be True    ${wide} > 200    The name has no room: it is ${wide} px wide
    Text Should Contain    found-1-says    FAKE-DECK-1
    Text Should Be    found-2-name    Test controller
    Text Should Be    found-3-name    ShuttlePRO v2
    Take Screenshot    controllers-none
    Click    found-1-add
    Text Should Be    control-1-name    Stream Deck XL
    Should Be Visible    control-open
    Click    control-add
    # it is not offered again
    Text Should Be    found-1-name    Test controller
    Should Not Be Visible    found-3-name
    Click    control-add-close
    Should Not Be Visible    control-found

A Second One Of The Same Kind Is Its Own
    [Tags]    DC-154    DC-155
    Plug In Controller    deck    FAKE-DECK-2    Stream Deck Mini    mini
    Add A Controller    deck
    Text Should Be    control-2-name    Stream Deck Mini
    Text Should Be    deck-cols    3
    Type Into    control-name    Deck by the door
    Text Should Be    control-2-name    Deck by the door
    Text Should Contain    control-2-says    Stream Deck Mini
    Click    deck-edit-0
    Click    deck-fn-pause
    Deck Key Should Be    0    label    Pause    nth=2
    Deck Key Should Be    0    label    Home goal
    Click    deck-skin-solarized-light
    Stream Deck Should Be    skin    solarized-light    nth=2
    Stream Deck Should Be    skin    lcars
    # the other one's settings, with nothing of this one's in them
    Click    control-1-name
    Text Should Be    deck-cols    8
    Text Should Be    control-name    ${EMPTY}
    Text Should Be    deck-edit-0    Shortcut

Off It Is Left Alone, And Not Plugged In It Is Marked
    [Tags]    DC-154    DC-85
    Add A Controller    midi
    Add A Controller    shuttle
    Pull Out Controller    deck    FAKE-DECK-2
    Text Should Contain    control-2-says    Not plugged in
    Should Be Visible    control-2-wrong
    Should Not Be Visible    control-1-wrong
    Should Be Visible    setup-wrong-controllers
    Take Screenshot    controllers-list
    Click    control-2-on
    Text Should Contain    control-2-says    Off
    Should Not Be Visible    control-2-wrong
    Should Not Be Visible    setup-wrong-controllers
    Click    control-1-on
    Stream Deck Should Be    enabled    false
    Click    control-1-on
    Stream Deck Should Be    deck    true
    Click    control-2-on
    Plug In Controller    deck    FAKE-DECK-2    Stream Deck Mini    mini
    Stream Deck Should Be    deck    true    nth=2

Everything Is Remembered
    [Tags]    DC-155
    Stop Client
    Start Client    --ovcp-terminal
    Client Should Be Connected
    Go To Setup    controllers
    Text Should Be    control-2-name    Deck by the door
    Text Should Be    control-4-name    ShuttlePRO v2
    Should Not Be Visible    control-found
    Text Should Contain    control-2-says    Not plugged in
    Plug In Controller    deck    FAKE-DECK-2    Stream Deck Mini    mini
    Text Should Contain    control-2-says    Connected
    Deck Key Should Be    0    label    Pause    nth=2
    Stream Deck Should Be    deck    true

Remove Asks Once More
    [Tags]    DC-154
    Open Controller    2
    Click    control-remove
    Text Should Be    control-remove    Click again
    Text Should Be    control-2-name    Deck by the door
    Text Should Be    control-remove    Remove    timeout=6s
    Click    control-remove
    Click    control-remove
    Text Should Be    control-2-name    Test controller
    Should Not Be Visible    control-open
    # and it can be added again, as from the start
    Add A Controller    deck
    Text Should Be    control-4-name    Stream Deck Mini
    Deck Key Should Be    0    label    Home goal    nth=2

What Was Set Before There Was A List Is Carried Over
    [Tags]    DC-155
    Stop Client
    Write Client Settings    deck=true    deck-brightness=30    deck-announce=toggle    shuttle=true    setupTab=deck
    Start Client    --ovcp-terminal
    Client Should Be Connected
    Go To    settings
    Should Be Visible    setup-controllers
    Text Should Be    control-1-name    Stream Deck XL
    Text Should Be    control-2-name    ShuttlePRO v2
    Stream Deck Should Be    enabled    true
    Stream Deck Should Be    brightness    30
    Stream Deck Should Be    announce    toggle
    ${kept}=    Kept Controllers
    Should Be Equal    ${kept}[0][serial]    FAKE-DECK-1
    Should Be Equal As Integers    ${{len($kept)}}    2
