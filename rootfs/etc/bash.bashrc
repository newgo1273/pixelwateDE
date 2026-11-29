# Monolithic2ic Global Bash Configuration
[ -z "$PS1" ] && return
PS1='\[\e[38;2;255;106;0m\]\u@\h\[\e[0m\]:\[\e[38;2;255;158;68m\]\w\[\e[0m\]\$ '
alias ls='ls --color=auto'
alias phi='/mn2/apps/mn2-phi'
alias nano='/mn2/apps/mn2-phi'
alias top='/mn2/apps/mn2-top'
alias fastfetch='fastfetch -c /etc/fastfetch/config.jsonc'
