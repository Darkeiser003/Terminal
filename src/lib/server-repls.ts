/** REPL que son clientes de un servidor: sin él se cierran con el error de su
 *  programa, que no dice qué hacer. Cada uno, con una orden de ejemplo para
 *  abrirlo desde una shell con los datos del usuario. */
const EXAMPLES: Record<string, string> = {
    postgresql: 'psql -h localhost -U postgres',
    mysql: 'mysql -h localhost -u root -p',
    mariadb: 'mariadb -h localhost -u root -p',
    mongodb: 'mongosh "mongodb://localhost:27017"',
    redis: 'redis-cli -h localhost -p 6379',
};

/** `lang:mysql`, `plugin:lang:mysql` o `wsl:Ubuntu:lang:mysql`. */
export function serverReplExample(envId: string | null | undefined): string | undefined {
    return EXAMPLES[/(?:^|:)lang:([\w-]+)$/u.exec(envId ?? '')?.[1] ?? ''];
}
