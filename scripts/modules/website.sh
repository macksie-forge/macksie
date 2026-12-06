cmd_website() {
for url in https://macksie.com https://www.macksie.com https://cloud.macksie.com
do
printf "%-35s" "$url"
curl -Ls -o /dev/null -w "%{http_code}\n" "$url"
done
}
