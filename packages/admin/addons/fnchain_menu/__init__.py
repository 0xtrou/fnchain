def uninstall_hook(env):
    """Bring the Discuss app back when this addon is removed."""
    menu = env.ref("mail.menu_root_discuss", raise_if_not_found=False)
    if menu:
        menu.active = True
