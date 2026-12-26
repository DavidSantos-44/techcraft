# Tatu: elegibilidade para se enrolar (QA)
Referência comportamental: [Java 1.20.5, Armored Paws](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-5), e tag de entidades do servidor 1.21.1 conferida por SHA-1. O patch corrige a classificação de ameaças para entidades já implementadas e impede enrolamento enquanto preso por trela ou em fuga. Água/ar e quatro segundos sem ameaça continuam no mecanismo existente.
Não calibra raio, fase das animações, memória de agressor, proteção de dano, periodicidade de escamas, spawn ou esquiva de aranhas. O perfil legado e formato ARD1/ARD2 são preservados.

O oráculo 1.21.1 confirmou zoglin na tag; cavalos esqueleto/zumbi não estão representados por MobKind. Seleção transitória explícita de corpo só em QA; o save frio ARD1/ARD2 não a persiste; entidades comuns mantêm os predicados anteriores.
