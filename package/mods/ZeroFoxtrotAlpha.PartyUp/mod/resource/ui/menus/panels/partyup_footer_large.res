"resource/ui/menus/panels/partyup_footer_large.res"
{
	PinFrame
	{
		ControlName				Label
		xpos					0
		ypos					0
		wide					%100
		tall					84
		labelText				""
	}

	FooterSizer0
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				0
		xpos					-1
		ypos					-1
		pin_to_sibling			PinFrame
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	BOTTOM_LEFT
	}

	FooterSizer1
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				1
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer2
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				2
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer3
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				3
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer4
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				4
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer5
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				5
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer6
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				6
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterSizer7
	{
		ControlName				Label
		InheritProperties		FooterSizer
		scriptID				7
		pin_to_sibling			FooterSizer0
		pin_corner_to_sibling	TOP_RIGHT
		pin_to_sibling_corner	TOP_RIGHT
	}

	RuiFooterButton0
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				0
		xpos					-124
		ypos					-24
		pin_to_sibling			PinFrame
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterTap0
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				0
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton0
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate0
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap0
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow0
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap0
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton1
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				1
		xpos					72
		pin_to_sibling			RuiFooterButton0
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap1
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				1
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton1
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate1
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap1
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow1
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap1
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton2
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				2
		xpos					72
		pin_to_sibling			RuiFooterButton1
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap2
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				2
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton2
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate2
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap2
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow2
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap2
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton3
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				3
		xpos					72
		pin_to_sibling			RuiFooterButton2
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap3
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				3
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton3
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate3
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap3
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow3
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap3
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton4
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				4
		xpos					72
		pin_to_sibling			RuiFooterButton3
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap4
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				4
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton4
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate4
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap4
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow4
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap4
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton5
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				5
		xpos					72
		pin_to_sibling			RuiFooterButton4
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap5
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				5
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton5
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate5
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap5
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow5
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap5
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton6
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				6
		xpos					72
		pin_to_sibling			RuiFooterButton5
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap6
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				6
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton6
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate6
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap6
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow6
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap6
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	RuiFooterButton7
	{
		ControlName				RuiButton
		InheritProperties		RuiFooterButton
		scriptID				7
		xpos					72
		pin_to_sibling			RuiFooterButton6
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_RIGHT
	}

	FooterTap7
	{
		ControlName				BaseModHybridButton
		style					RuiSmallButton
		scriptID				7
		wide					120
		tall					84
		zpos					5
		visible					0
		labelText				""
		xpos					28
		pin_to_sibling			RuiFooterButton7
		pin_corner_to_sibling	LEFT
		pin_to_sibling_corner	LEFT
	}

	FooterPlate7
	{
		ControlName				RuiPanel
		wide					120
		tall					84
		zpos					1
		visible					0
		rui						"ui/basic_border_box.rpak"
		pin_to_sibling			FooterTap7
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}

	FooterGlow7
	{
		ControlName				ImagePanel
		wide					120
		tall					84
		zpos					2
		visible					0
		scaleImage				1
		image					"vgui/white"
		drawColor				"255 255 255 56"
		pin_to_sibling			FooterTap7
		pin_corner_to_sibling	TOP_LEFT
		pin_to_sibling_corner	TOP_LEFT
	}
}
