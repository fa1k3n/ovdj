*** Settings ***
Documentation     A server on another computer (#208): the desktop app asks for its PIN once, and is known from then on. The server
...               listens on this computer's own address on the network, where it takes the app for another computer's.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The PIN Pairs This Computer Once
    [Tags]    DC-92
    Restart OVCP Server As Another Computer
    # a key makes the window the active one, as it is for a person
    Press Key    Tab
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    # the dialog comes by itself, ready to be typed in
    Text Should Be    pair-title    Pair with ${{ $there.removesuffix(":5270") }}
    Wait Until Keyword Succeeds    5s    0.1s    Keys Are In    pair-pin
    Should Be Disabled    pair-go
    Text Should Contain    server-status    does not know this computer yet
    Should Be Visible    setup-wrong-server
    Take Screenshot    pair-asks
    # a letter is not taken, and five digits are too few
    Type Into    pair-pin    12a345
    Text Should Be    pair-pin    12345
    Should Be Disabled    pair-go
    Type Into    pair-pin    000000
    Click    pair-go
    Text Should Contain    pair-error    Wrong PIN
    Text Should Be    pair-pin    ${EMPTY}
    Keys Are In    pair-pin
    Take Screenshot    pair-wrong
    ${pin}=    The Servers PIN
    # as it may be pasted, and sent with Enter
    Type Into    pair-pin    ${{ $pin[:3] + " " + $pin[3:] }}
    Should Not Be Visible    pair-error
    Press Key    Return
    Text Should Be    server-status    Connected to ${there}
    Should Not Be Visible    offline-banner
    Should Not Be Visible    pair-dialog
    # it may do everything
    Go To    in-game
    Click    ovcp-announce
    OVCP Log Should Contain    DUCK
    # known at the next start of the app
    Stop Client
    Start Client    --ovcp-terminal
    Text Should Be    ovcp-conn    Connected
    OVCP Log Should Contain    TOKEN …

The PIN For Another Screen
    [Tags]    DC-93
    Go To Setup    server
    Click    pair-show
    # the PIN is for the role that is chosen, so it is not the one in the log
    Text Should Contain    pair-role-says    Play shortcuts
    ${pin}=    Get Property    pair-shown    text
    Take Screenshot    pair-another
    ${reply}=    Other Client Sends    PAIR ${pin} Phone
    Should Start With    ${reply}    201
    Text Should Contain    device-1    Phone | Connected | Volunteer
    Click    pair-show
    Should Not Be Visible    pair-shown

A Server That Has Forgotten It Asks Again
    [Tags]    DC-92
    Go To Setup    server
    # not while it is the only Admin (#846)
    Forget This Computer
    Text Should Contain    toast    only Admin
    Should Not Be Visible    pair-dialog
    Click    device-1-cog
    Click    device-role-admin
    Text Should Contain    device-1    Phone | Connected | Admin
    Forget This Computer
    Should Be Visible    pair-pin
    Text Should Contain    server-status    does not know this computer yet

Without An Engine To Go Back To The Dialog Goes Away Until It Is Asked For
    [Tags]    DC-92
    # this engine is the only one that has let it in: Esc puts the dialog away, and the page says what is wrong
    Press Key    Escape
    Should Not Be Visible    pair-dialog
    Should Not Be Visible    pair-panel
    Text Should Contain    offline-text    Press here to enter the PIN
    Take Screenshot    pair-away
    Click    offline-banner
    Should Be Visible    pair-pin
    Click    pair-cancel
    Click    pair-enter
    Should Be Visible    pair-pin
    Click    pair-cancel
    # In-game says it too
    Go To    in-game
    Text Should Contain    ovcp-offline    not paired
    Text Should Be    ovcp-conn    Not paired
    Take Screenshot    pair-ingame-away
    Click    ovcp-offline
    Should Be Visible    pair-pin
    Take Screenshot    pair-ingame
    # and at the next start it asks by itself
    Click    pair-cancel
    Stop Client
    Start Client
    Should Be Visible    pair-pin

Cancel Goes Back To The Engine There Was Before
    [Tags]    DC-92
    ${there}=    OVCP Address
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Should Not Be Visible    pair-dialog
    Go To Setup    server
    Text Should Be    server-status    Connected to ${there}
    ${other}=    Another Address Of The Server
    Type Into    server-url    ${other}
    Click    btn-connect
    Text Should Be    pair-title    Pair with ${other}
    Click    pair-cancel
    Text Should Be    server-status    Connected to ${there}
    Text Should Be    server-url    ${there}
    Should Not Be Visible    pair-dialog

After Too Many Wrong PINs The Field Is Closed
    [Tags]    DC-92
    # there is an Admin, so the PIN in the log made this computer a Volunteer: it has no list, and a button of its own
    Text Should Contain    my-role    Its role is Volunteer
    # it asks first
    Click    pair-forget
    Should Be Visible    forget-title
    Click    forget-no
    Text Should Contain    my-role    Its role is Volunteer
    Click    pair-forget
    Click    forget-yes
    Should Be Visible    pair-dialog
    FOR    ${i}    IN RANGE    6
        Wait Until Keyword Succeeds    5s    0.1s    Text Should Be    pair-pin    ${EMPTY}
        Type Into    pair-pin    00000${i}
        Click    pair-go
    END
    Text Should Contain    pair-error    Too many wrong PINs
    Should Be Disabled    pair-pin
    Should Be Disabled    pair-go
    Keys Are In    pair-cancel
    Take Screenshot    pair-closed
    Click    pair-cancel
    Should Not Be Visible    pair-dialog

*** Keywords ***
Forget This Computer
    Click    device-0-cog
    Click    device-forget
    Click    forget-yes

Keys Are In
    [Arguments]    ${name}
    ${has}=    Has The Keys    ${name}
    Should Be True    ${has}
