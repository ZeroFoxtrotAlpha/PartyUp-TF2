untyped
// Only in the package on Thunderstore. Mod managers put a package's scripts in your game and leave its plugin out.
// Then the Party page has one button, Finish Installing, and it says how to add the plugin. Everything for that came
// with the package (the "finish" folder), so nothing is downloaded. When PartyUp is complete, none of this shows.

global function PartyUp_FinishInit

const string FINISH_VERSION = "@version@"
const string FINISH_HELPER = "PartyUpSteam.exe"
const string FINISH_OTHER_WAYS = "https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#install"
const float FINISH_TICK = 0.25
const float FINISH_TELL_AFTER = 3.0

struct
{
	array<var> pages // the Party page, in both sizes
	string problem = ""
	float lobbySince = -1.0
} file

void function PartyUp_FinishInit()
{
	thread PartyUp_FinishThink()
}

void function PartyUp_FinishThink()
{
	for ( ;; )
	{
		file.problem = PartyUp_FinishProblem()
		if ( file.problem != "" )
		{
			PartyUp_FinishTakePage()
			PartyUp_FinishTell()
		}
		else if ( PartyUp_GetStatus().helperVersion == FINISH_VERSION )
		{
			// All of it is here and fits together. If that changes one day, it's news again.
			if ( GetConVarBool( "party_finish_told" ) )
			{
				SetConVarBool( "party_finish_told", false )
				SavePlayerSettings()
			}
			return
		}
		wait FINISH_TICK
	}
}

// What's wrong, or "".
string function PartyUp_FinishProblem()
{
	if ( !PU_Complete() )
		return "#PU_FINISH_NO_PLUGIN"
	table st = PartyUp_GetStatus()
	string helper = expect string( st.helperVersion )
	if ( helper != "" && helper != FINISH_VERSION )
		return "#PU_FINISH_DOESNT_FIT"
	string error = expect string( st.error )
	return error.find( FINISH_HELPER ) == null ? "" : "#PU_FINISH_NO_HELPER"
}

// ---------------------------------------------------------------- the Party page

void function PartyUp_FinishTakePage()
{
	var menu = GetMenu( "PartyUpHubMenu" )
	if ( file.pages.contains( menu ) )
		return
	file.pages.append( menu )
	AddMenuEventHandler( menu, eUIEvent.MENU_OPEN, PartyUp_FinishPageOpened )
	var button = Hud_GetChild( menu, "BtnAction0" )
	AddButtonEventHandler( button, UIE_CLICK, PartyUp_FinishClicked )
	AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_FinishFocused )
	if ( uiGlobal.activeMenu == menu )
		PartyUp_FinishDraw( menu )
}

void function PartyUp_FinishPageOpened()
{
	if ( file.problem == "" )
	{
		PartyUp_HubOpened()
		return
	}
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	PartyUp_FinishDraw( GetMenu( "PartyUpHubMenu" ) )
}

// The page as it is without a party, with one button and what's wrong.
void function PartyUp_FinishDraw( var menu )
{
	PartyUp_HubRender()
	int rows = PartyUp_CountRows( menu, "BtnAction" )
	for ( int i = 0; i < rows; i++ )
	{
		PartyUp_ShowButton( Hud_GetChild( menu, "BtnAction" + i ), i == 0, i == 0 ? Localize( "#PU_FINISH_INSTALLING" ) : "" )
		Hud_SetVisible( Hud_GetChild( menu, "DimAction" + i ), false )
	}
	int lines = PartyUp_CountRows( menu, "LblInfo" )
	for ( int i = 0; i < lines; i++ )
		Hud_SetText( Hud_GetChild( menu, "LblInfo" + i ), i == 0 ? Localize( file.problem ) : "" )
	Hud_SetFocused( Hud_GetChild( menu, "BtnAction0" ) )
	PartyUp_FinishFocused( null )
}

void function PartyUp_FinishFocused( var button )
{
	if ( file.problem != "" )
		Hud_SetText( Hud_GetChild( GetMenu( "PartyUpHubMenu" ), "Description" ), Localize( "#PU_FINISH_INSTALLING_HELP" ) )
}

void function PartyUp_FinishClicked( var button )
{
	if ( file.problem != "" )
		PartyUp_FinishSteps()
}

// ---------------------------------------------------------------- what to do

void function PartyUp_FinishSteps()
{
	DialogData dialogData
	dialogData.header = Localize( "#PU_FINISH_HEADER" )
	dialogData.message = Localize( "#PU_FINISH_STEPS" )
	AddDialogButton( dialogData, "#OK" )
	AddDialogButton( dialogData, Localize( "#PU_FINISH_OTHER_WAYS" ), PartyUp_FinishOtherWays )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

void function PartyUp_FinishOtherWays()
{
	LaunchExternalWebBrowser( FINISH_OTHER_WAYS, WEBBROWSER_FLAG_FORCEEXTERNAL )
}

// Once, when the lobby has been there for a moment and nothing else is on top of it.
void function PartyUp_FinishTell()
{
	if ( GetConVarBool( "party_finish_told" ) )
		return
	bool free = IsFullyConnected() && IsLobby() && uiGlobal.activeMenu == GetMenu( "LobbyMenu" )
	if ( !free || file.lobbySince < 0.0 || Time() < file.lobbySince )
	{
		file.lobbySince = free ? Time() : -1.0
		return
	}
	if ( Time() - file.lobbySince < FINISH_TELL_AFTER )
		return
	SetConVarBool( "party_finish_told", true )
	SavePlayerSettings()
	DialogData dialogData
	dialogData.header = Localize( "#PU_FINISH_TELL_HEADER" )
	dialogData.message = Localize( "#PU_FINISH_TELL" )
	AddDialogButton( dialogData, Localize( "#PU_FINISH_INSTALLING" ), PartyUp_FinishSteps )
	AddDialogButton( dialogData, Localize( "#PU_FINISH_NOT_NOW" ) )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}
