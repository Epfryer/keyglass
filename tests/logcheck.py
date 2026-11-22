"""Allow only documented UI debug messages; preserve unknown JS and panic failures."""
DEBUG_PREFIXES=('dropdown ', 'flash ', 'lesson ', 'learning strip ', 'guide open: focus on ')
def unexpected_js_or_panics(text):
    bad=[]
    for line in text.splitlines():
        if 'panic' in line.lower():
            bad.append(line)
        elif 'js: ' in line and not line.split('js: ',1)[1].startswith(DEBUG_PREFIXES):
            bad.append(line)
    return bad
